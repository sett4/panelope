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

pub fn plan(landscape: &[bool], spread: bool, rtl: bool, settings: Layout) -> Vec<Vec<Position>> {
    let mut frames = Vec::new();
    let mut page = 0;
    let whole = |page| Position {
        page,
        part: Part::Whole,
    };
    let single = |index: usize| {
        !spread
            || (index == 0 && (settings.cover_alone ^ settings.offset))
            || (landscape[index] && (settings.landscape_alone || settings.split))
    };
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
    fn split_follows_direction() {
        let settings = Layout {
            split: true,
            ..Layout::default()
        };
        assert_eq!(plan(&[true], false, true, settings)[0][0].part, Part::Right);
        assert_eq!(plan(&[true], false, false, settings)[0][0].part, Part::Left);
    }
}
