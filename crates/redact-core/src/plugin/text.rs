//! Results of a [`TextClassifier`](super::TextClassifier).

use std::ops::Range;

use super::PluginError;
use crate::sidecar::{Confidence, EntityType};

/// A personal detail found in a line of text: where it is and what kind, never the text.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityMatch {
    entity_type: EntityType,
    start: usize,
    end: usize,
    score: Confidence,
}

impl EntityMatch {
    /// Builds a match over the byte range `start..end`, which must not be empty.
    pub fn new(
        entity_type: EntityType,
        start: usize,
        end: usize,
        score: Confidence,
    ) -> Result<Self, PluginError> {
        if start >= end {
            return Err(PluginError::InvalidInput("match range must not be empty"));
        }
        Ok(Self {
            entity_type,
            start,
            end,
            score,
        })
    }

    /// Kind of detail.
    pub const fn entity_type(&self) -> EntityType {
        self.entity_type
    }

    /// Byte range in the classified text.
    pub const fn byte_range(&self) -> Range<usize> {
        self.start..self.end
    }

    /// Classifier score.
    pub const fn score(&self) -> Confidence {
        self.score
    }
}
