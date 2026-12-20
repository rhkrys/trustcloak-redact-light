//! Pipeline events for [`EventHook`](super::EventHook).

/// A pipeline stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Pass 1: decode and detect.
    Analyse,
    /// Review edits between the passes.
    Review,
    /// Pass 2: apply masks and encode.
    Render,
}

/// Something that happened in the pipeline. Events carry no content, only stages and counts.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PipelineEvent {
    /// A stage started.
    Started {
        /// The stage.
        stage: Stage,
    },
    /// Frames processed so far in a stage.
    Progress {
        /// The stage.
        stage: Stage,
        /// Frames done.
        frames_done: u64,
        /// Total frames, if known.
        frames_total: Option<u64>,
    },
    /// A review revision was appended to the sidecar.
    RevisionAppended {
        /// Its number.
        number: u32,
    },
    /// A stage finished successfully.
    Finished {
        /// The stage.
        stage: Stage,
    },
    /// A stage failed. No output was committed.
    Failed {
        /// The stage.
        stage: Stage,
    },
}
