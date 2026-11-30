//! The selection rules of Seal's `FormatPage`: what picking one format does to the others, and which
//! formats end up in the download.

use crate::engine::Format;

#[derive(Clone, Debug, Default)]
pub struct Selection {
    /// `videoInfo.formats`, newest listed first (Seal reverses yt-dlp's order).
    pub video_only: Vec<Format>,
    pub audio_only: Vec<Format>,
    pub video_audio: Vec<Format>,
    /// What yt-dlp would pick on its own (`requestedFormats`).
    pub suggested: Vec<Format>,
    pub suggested_selected: bool,
    pub sel_video_audio: Option<usize>,
    pub sel_video_only: Option<usize>,
    pub sel_audio_only: Vec<usize>,
    /// `MERGE_MULTI_AUDIO_STREAM` and not audio-only mode: several audio formats may be picked.
    pub merge_audio: bool,
    pub limit_video_only: usize,
    pub limit_audio_only: usize,
    pub limit_video_audio: usize,
}

impl Selection {
    pub fn new(all: Vec<Format>, suggested: Vec<Format>, merge_audio: bool) -> Self {
        let rev = |f: &dyn Fn(&Format) -> bool| all.iter().filter(|x| f(x)).cloned().rev().collect::<Vec<_>>();
        Selection {
            video_only: rev(&|f| f.vcodec != "none" && f.acodec == "none"),
            audio_only: rev(&|f| f.acodec != "none" && f.vcodec == "none"),
            video_audio: rev(&|f| f.acodec != "none" && f.vcodec != "none"),
            suggested_selected: !suggested.is_empty(),
            suggested,
            merge_audio,
            limit_video_only: 6,
            limit_audio_only: 6,
            limit_video_audio: 6,
            ..Default::default()
        }
    }

    pub fn click_suggested(&mut self) {
        self.suggested_selected = true;
        self.sel_audio_only.clear();
        self.sel_video_audio = None;
        self.sel_video_only = None;
    }

    pub fn click_audio_only(&mut self, i: usize) {
        if let Some(p) = self.sel_audio_only.iter().position(|x| *x == i) {
            self.sel_audio_only.remove(p);
        } else {
            if !self.merge_audio {
                self.sel_audio_only.clear();
            }
            self.suggested_selected = false;
            self.sel_audio_only.push(i);
        }
    }

    pub fn click_video_only(&mut self, i: usize) {
        if self.sel_video_only == Some(i) {
            self.sel_video_only = None;
        } else {
            self.sel_video_audio = None;
            self.suggested_selected = false;
            self.sel_video_only = Some(i);
        }
    }

    pub fn click_video_audio(&mut self, i: usize) {
        if self.sel_video_audio == Some(i) {
            self.sel_video_audio = None;
        } else {
            self.sel_audio_only.clear();
            self.sel_video_only = None;
            self.suggested_selected = false;
            self.sel_video_audio = Some(i);
        }
    }

    /// `formatList`: the formats the task will download.
    pub fn chosen(&self) -> Vec<Format> {
        if self.suggested_selected {
            return self.suggested.clone();
        }
        let mut out: Vec<Format> = self.sel_audio_only.iter().filter_map(|i| self.audio_only.get(*i).cloned()).collect();
        if let Some(f) = self.sel_video_audio.and_then(|i| self.video_audio.get(i)) {
            out.push(f.clone());
        }
        if let Some(f) = self.sel_video_only.and_then(|i| self.video_only.get(i)) {
            out.push(f.clone());
        }
        out
    }

    /// The Download button shows once something is chosen.
    pub fn can_download(&self) -> bool {
        self.suggested_selected || !self.chosen().is_empty()
    }

    /// `TaskFactory.createWithConfigurations`: the `-f` string and whether several audio streams merge.
    pub fn format_id(&self) -> (String, bool, bool) {
        let list = self.chosen();
        let audio_count = list.iter().filter(|f| !f.has_video() && f.has_audio()).count();
        let audio_only = audio_count > 0 && !list.iter().any(|f| f.has_video());
        let id = list.iter().map(|f| f.id.clone()).collect::<Vec<_>>().join("+");
        (id, audio_count > 1, audio_only)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(id: &str, v: &str, a: &str) -> Format {
        Format { id: id.into(), vcodec: v.into(), acodec: a.into(), ..Default::default() }
    }

    fn sample(merge: bool) -> Selection {
        let all = vec![f("18", "avc1", "mp4a"), f("137", "avc1", "none"), f("248", "vp9", "none"), f("140", "none", "mp4a"), f("251", "none", "opus")];
        Selection::new(all, vec![f("248", "vp9", "none"), f("251", "none", "opus")], merge)
    }

    #[test]
    fn sections_are_split_and_reversed() {
        let s = sample(false);
        assert_eq!(s.video_only.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["248", "137"]);
        assert_eq!(s.audio_only.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["251", "140"]);
        assert_eq!(s.video_audio.len(), 1);
        assert!(s.suggested_selected, "yt-dlp's own pick starts selected");
        assert_eq!(s.format_id().0, "248+251");
    }

    #[test]
    fn picking_a_format_drops_the_suggestion() {
        let mut s = sample(false);
        s.click_audio_only(1);
        assert!(!s.suggested_selected);
        assert_eq!(s.format_id().0, "140");
        s.click_video_only(0);
        assert_eq!(s.format_id().0, "140+248");
    }

    #[test]
    fn video_with_audio_excludes_the_others() {
        let mut s = sample(false);
        s.click_audio_only(0);
        s.click_video_only(1);
        s.click_video_audio(0);
        assert_eq!(s.format_id().0, "18");
        assert!(s.sel_audio_only.is_empty() && s.sel_video_only.is_none());
    }

    #[test]
    fn several_audio_streams_only_when_merging_is_on() {
        let mut one = sample(false);
        one.click_audio_only(0);
        one.click_audio_only(1);
        assert_eq!(one.sel_audio_only, vec![1]);
        let mut many = sample(true);
        many.click_audio_only(0);
        many.click_audio_only(1);
        let (id, merge, audio_only) = many.format_id();
        assert_eq!(id, "251+140");
        assert!(merge && audio_only);
    }

    #[test]
    fn clicking_again_unselects_and_nothing_chosen_disables_download() {
        let mut s = sample(false);
        s.click_video_only(0);
        s.click_video_only(0);
        assert!(!s.can_download());
        s.click_suggested();
        assert!(s.can_download());
    }
}
