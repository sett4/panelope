#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    Ord,
    PartialOrd,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Part {
    #[default]
    Whole,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub page: usize,
    pub part: Part,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Layout {
    pub cover_alone: bool,
    pub landscape_alone: bool,
    pub split: bool,
    pub offset: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            cover_alone: true,
            landscape_alone: true,
            split: false,
            offset: false,
        }
    }
}

fn single(landscape: &[bool], index: usize, settings: Layout) -> bool {
    (index == 0 && (settings.cover_alone ^ settings.offset))
        || (landscape[index] && (settings.landscape_alone || settings.split))
}

pub fn shift_target(
    frames: &[Vec<Position>],
    current: usize,
    forward: bool,
) -> Option<(usize, Position)> {
    let frame = &frames[current];
    if forward && frame.len() == 2 {
        Some((current, frame[1]))
    } else if forward {
        frames.get(current + 1).map(|frame| (current + 1, frame[0]))
    } else {
        let previous = current.checked_sub(1)?;
        Some((previous, *frames[previous].last().unwrap()))
    }
}

// A correction changes the pairing of a run bounded by mandatory single pages.
pub fn flip_run(landscape: &[bool], settings: Layout, offsets: &mut Vec<usize>, page: usize) {
    let start = (0..page)
        .rev()
        .find(|&index| single(landscape, index, settings))
        .map_or(0, |index| index + 1);
    match offsets.binary_search(&start) {
        Ok(index) => {
            offsets.remove(index);
        }
        Err(index) => offsets.insert(index, start),
    }
}

pub fn plan(
    landscape: &[bool],
    spread: bool,
    rtl: bool,
    settings: Layout,
    offsets: &[usize],
) -> Vec<Vec<Position>> {
    let mut frames = Vec::new();
    let mut page = 0;
    let whole = |page| Position {
        page,
        part: Part::Whole,
    };
    let single =
        |index: usize| !spread || single(landscape, index, settings) || offsets.contains(&index);
    while page < landscape.len() {
        if landscape[page] && settings.split {
            let parts = if rtl {
                [Part::Right, Part::Left]
            } else {
                [Part::Left, Part::Right]
            };
            frames.extend(parts.map(|part| vec![Position { page, part }]));
            page += 1;
        } else if single(page) || page + 1 == landscape.len() || single(page + 1) {
            frames.push(vec![whole(page)]);
            page += 1;
        } else {
            frames.push(vec![whole(page), whole(page + 1)]);
            page += 2;
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_landscape_and_tail() {
        let frames = plan(
            &[false, false, false, true, false],
            true,
            true,
            Layout::default(),
            &[],
        );
        assert_eq!(
            frames
                .iter()
                .map(|f| f.iter().map(|p| p.page).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec![0], vec![1, 2], vec![3], vec![4]]
        );
    }
    #[test]
    fn shift_realigns_only_the_current_run() {
        let landscape = [false, false, false, true, false, false, false, false, false];
        let settings = Layout::default();
        let mut offsets = Vec::new();
        for rtl in [true, false] {
            let original = plan(&landscape, true, rtl, settings, &offsets);
            let (_, target) = shift_target(&original, 3, true).unwrap();
            assert_eq!(target.page, 5);
            flip_run(&landscape, settings, &mut offsets, target.page);
            let shifted = plan(&landscape, true, rtl, settings, &offsets);
            let pages: Vec<Vec<_>> = shifted
                .iter()
                .map(|f| f.iter().map(|p| p.page).collect())
                .collect();
            assert_eq!(
                pages,
                vec![
                    vec![0],
                    vec![1, 2],
                    vec![3],
                    vec![4],
                    vec![5, 6],
                    vec![7, 8]
                ]
            );
            let (_, target) = shift_target(&shifted, 4, false).unwrap();
            assert_eq!(target.page, 4);
            flip_run(&landscape, settings, &mut offsets, target.page);
            assert_eq!(plan(&landscape, true, rtl, settings, &offsets), original);
            assert_eq!(shift_target(&original, 0, false), None);
            assert_eq!(shift_target(&original, original.len() - 1, true), None);
        }
    }

    #[test]
    fn shift_preserves_split_navigation() {
        let settings = Layout {
            split: true,
            ..Layout::default()
        };
        let frames = plan(&[true, false, false], true, true, settings, &[]);
        assert_eq!(shift_target(&frames, 0, true).unwrap().1.part, Part::Left);
        assert_eq!(shift_target(&frames, 1, false).unwrap().1.part, Part::Right);
        assert_eq!(shift_target(&frames, 2, false).unwrap().1.part, Part::Left);
    }
    #[test]
    fn split_follows_direction() {
        let settings = Layout {
            split: true,
            ..Layout::default()
        };
        assert_eq!(
            plan(&[true], false, true, settings, &[])[0][0].part,
            Part::Right
        );
        assert_eq!(
            plan(&[true], false, false, settings, &[])[0][0].part,
            Part::Left
        );
    }
}
