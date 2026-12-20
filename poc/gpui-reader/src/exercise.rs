use crate::Reader;
use gpui::{AsyncWindowContext, Context, WeakEntity, Window};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const READ_INTERVAL: Duration = Duration::from_millis(180);
const TIMEOUT: Duration = Duration::from_secs(10);

pub fn start(window: &Window, cx: &Context<Reader>) {
    cx.spawn_in(window, async move |reader, cx| {
        match run(&reader, cx).await {
            Ok(()) => eprintln!("exercise_complete"),
            Err(error) => eprintln!("exercise_error {error:#}"),
        }
        let _ = reader.update_in(cx, |_, _, cx| cx.quit());
    })
    .detach();
}

async fn wait_for_frame(
    reader: &WeakEntity<Reader>,
    cx: &mut AsyncWindowContext,
) -> anyhow::Result<()> {
    let started = Instant::now();
    loop {
        let ready = reader.update_in(cx, |reader, _, _| {
            if let Some(error) = &reader.error {
                anyhow::bail!("{error}");
            }
            Ok(reader.book.is_some()
                && reader.last_frame == reader.request
                && !reader.pages.is_empty())
        })??;
        if ready {
            return Ok(());
        }
        anyhow::ensure!(started.elapsed() < TIMEOUT, "Timed out waiting for frame");
        cx.background_executor()
            .timer(Duration::from_millis(5))
            .await;
    }
}

async fn step(
    reader: &WeakEntity<Reader>,
    cx: &mut AsyncWindowContext,
    forward: bool,
) -> anyhow::Result<()> {
    reader.update_in(cx, |reader, window, cx| {
        reader.navigate(forward, window, cx)
    })?;
    wait_for_frame(reader, cx).await?;
    Ok(())
}

async fn run(reader: &WeakEntity<Reader>, cx: &mut AsyncWindowContext) -> anyhow::Result<()> {
    wait_for_frame(reader, cx).await?;
    let len = reader.update_in(cx, |reader, _, _| {
        reader.book.as_ref().map_or(0, |book| book.len())
    })?;
    anyhow::ensure!(len >= 32, "Exercise requires at least 32 pages");
    if reader.update_in(cx, |reader, _, _| {
        reader.book.as_ref().is_some_and(|book| book.is_pdf())
    })? {
        check_pdf(reader, cx).await?;
    }

    let trials = std::env::var("PANELOPE_EXERCISE_TRIALS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1);
    anyhow::ensure!((1..=20).contains(&trials), "Trial count must be 1–20");
    let path = reader.update_in(cx, |reader, _, _| {
        reader.book.as_ref().unwrap().path.clone()
    })?;
    for trial in 0..trials {
        if trials > 1 {
            let prefetch = trial % 2 != 0;
            eprintln!("trial begin={} prefetch={}", trial + 1, prefetch);
            reader.update_in(cx, |reader, window, cx| {
                reader.prefetch = prefetch;
                reader.open(path.clone(), window, cx);
            })?;
            wait_for_frame(reader, cx).await?;
        }
        run_trial(reader, cx).await?;
        eprintln!("trial end={}", trial + 1);
    }

    if let Some(path) = std::env::var_os("PANELOPE_EXERCISE_SWITCH") {
        eprintln!("phase switch");
        reader.update_in(cx, |reader, window, cx| {
            reader.navigate(true, window, cx);
            reader.open(PathBuf::from(path), window, cx);
        })?;
        wait_for_frame(reader, cx).await?;
        let (indices, count) = reader.update_in(cx, |reader, _, _| {
            (
                reader.pages.iter().map(|p| p.key.index).collect::<Vec<_>>(),
                reader.cache.len(),
            )
        })?;
        anyhow::ensure!(
            indices == [0],
            "Book switch displayed wrong page: {indices:?}"
        );
        eprintln!("switch_complete first=1 entries={count}");
    }
    Ok(())
}

async fn run_trial(reader: &WeakEntity<Reader>, cx: &mut AsyncWindowContext) -> anyhow::Result<()> {
    eprintln!("phase forward");
    for _ in 0..20 {
        cx.background_executor().timer(READ_INTERVAL).await;
        step(reader, cx, true).await?;
    }
    eprintln!("phase reverse");
    for _ in 0..8 {
        cx.background_executor().timer(READ_INTERVAL).await;
        step(reader, cx, false).await?;
    }

    eprintln!("phase burst");
    for _ in 0..12 {
        reader.update_in(cx, |reader, window, cx| reader.navigate(true, window, cx))?;
        cx.background_executor()
            .timer(Duration::from_millis(5))
            .await;
    }
    wait_for_frame(reader, cx).await?;
    let indices = reader.update_in(cx, |reader, _, _| {
        reader.pages.iter().map(|p| p.key.index).collect::<Vec<_>>()
    })?;
    anyhow::ensure!(indices == [24], "Burst ended on wrong page: {indices:?}");
    eprintln!("burst_complete first=25");

    Ok(())
}

async fn check_pdf(reader: &WeakEntity<Reader>, cx: &mut AsyncWindowContext) -> anyhow::Result<()> {
    let first_edge = reader.update_in(cx, |reader, _, _| reader.pdf_edge.unwrap())?;
    if first_edge == crate::book::MAX_TEXTURE_EDGE {
        reader.update_in(cx, |reader, window, cx| reader.change_zoom(0.5, window, cx))?;
        wait_for_frame(reader, cx).await?;
    }
    let before = reader.update_in(cx, |reader, _, _| {
        let page = &reader.pages[0];
        (page.key.edge.unwrap(), page.width, page.height)
    })?;
    reader.update_in(cx, |reader, window, cx| reader.change_zoom(2.0, window, cx))?;
    wait_for_frame(reader, cx).await?;
    let after = reader.update_in(cx, |reader, _, _| {
        let page = &reader.pages[0];
        (page.key.edge.unwrap(), page.width, page.height)
    })?;
    anyhow::ensure!(
        after.0 > before.0 && after.1 > before.1 && after.2 > before.2,
        "PDF zoom did not rerender the page: {before:?} -> {after:?}"
    );
    eprintln!(
        "pdf_zoom_complete before_edge={} before_width={} before_height={} after_edge={} after_width={} after_height={}",
        before.0, before.1, before.2, after.0, after.1, after.2
    );
    reader.update_in(cx, |reader, window, cx| reader.fit(window, cx))?;
    wait_for_frame(reader, cx).await?;
    reader.update_in(cx, |reader, window, cx| reader.toggle_mode(window, cx))?;
    wait_for_frame(reader, cx).await?;
    step(reader, cx, true).await?;
    let indices = reader.update_in(cx, |reader, _, _| {
        reader
            .pages
            .iter()
            .map(|page| page.key.index)
            .collect::<Vec<_>>()
    })?;
    anyhow::ensure!(indices == [1, 2], "PDF spread should contain pages 2 and 3");
    eprintln!("pdf_spread_complete pages=2,3");
    reader.update_in(cx, |reader, window, cx| {
        reader.jump(false, window, cx);
        reader.toggle_mode(window, cx);
    })?;
    wait_for_frame(reader, cx).await?;
    Ok(())
}
