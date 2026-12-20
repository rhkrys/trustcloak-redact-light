//! The plug-in traits can be implemented by simple test doubles and used as trait objects.

mod common;

use common::{conf, header};
use redact_core::frame::{BoundingBox, Detection, Frame};
use redact_core::plugin::{
    Detector, EntityMatch, EventHook, FrameSource, OutputSink, PipelineEvent, PluginError, Profile,
    Stage, TextClassifier,
};
use redact_core::sidecar::{EntityType, ModelRef, ProfileId, Settings, SourceInfo, TrackClass};

fn frame(index: u64) -> Frame {
    Frame::rgb24(index, common::nz(2), common::nz(2), vec![0; 12]).expect("valid frame")
}

struct VecSource {
    info: SourceInfo,
    frames: Vec<Frame>,
}

impl FrameSource for VecSource {
    fn source_info(&self) -> &SourceInfo {
        &self.info
    }

    fn next_frame(&mut self) -> Result<Option<Frame>, PluginError> {
        if self.frames.is_empty() {
            Ok(None)
        } else {
            Ok(Some(self.frames.remove(0)))
        }
    }
}

#[derive(Default)]
struct CountingSink {
    written: u64,
    finished: bool,
}

impl OutputSink for CountingSink {
    fn write_frame(&mut self, _frame: &Frame) -> Result<(), PluginError> {
        if self.finished {
            return Err(PluginError::InvalidInput("sink already finished"));
        }
        self.written += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<(), PluginError> {
        self.finished = true;
        Ok(())
    }
}

struct FixedProfile(Settings);

impl Profile for FixedProfile {
    fn id(&self) -> ProfileId {
        self.0.profile.clone()
    }

    fn default_settings(&self) -> Settings {
        self.0.clone()
    }
}

#[derive(Default)]
struct RecordingHook {
    events: std::sync::Mutex<Vec<PipelineEvent>>,
}

impl EventHook for RecordingHook {
    fn on_event(&self, event: &PipelineEvent) -> Result<(), PluginError> {
        self.events
            .lock()
            .expect("not poisoned")
            .push(event.clone());
        Ok(())
    }
}

struct FixedDetector;

impl Detector for FixedDetector {
    fn model(&self) -> Option<&ModelRef> {
        None
    }

    fn classes(&self) -> &[TrackClass] {
        &[TrackClass::Face]
    }

    fn detect(&mut self, _frame: &Frame) -> Result<Vec<Detection>, PluginError> {
        let bbox = BoundingBox::new(0.0, 0.0, 1.0, 1.0)?;
        Ok(vec![Detection::new(
            TrackClass::Face,
            None,
            bbox,
            conf(0.9),
        )?])
    }
}

/// Finds the first `@` and reports the whole string as one e-mail match.
struct AtSignClassifier;

impl TextClassifier for AtSignClassifier {
    fn entity_types(&self) -> &[EntityType] {
        &[EntityType::Email]
    }

    fn classify(&mut self, text: &str) -> Result<Vec<EntityMatch>, PluginError> {
        if !text.contains('@') {
            return Ok(Vec::new());
        }
        Ok(vec![EntityMatch::new(
            EntityType::Email,
            0,
            text.len(),
            conf(1.0),
        )?])
    }
}

#[test]
fn source_detector_and_sink_work_as_trait_objects() {
    let mut source: Box<dyn FrameSource> = Box::new(VecSource {
        info: header().source,
        frames: vec![frame(0), frame(1)],
    });
    let mut detector: Box<dyn Detector> = Box::new(FixedDetector);
    let mut sink = CountingSink::default();
    let mut detections = 0;

    while let Some(next) = source.next_frame().expect("source works") {
        detections += detector.detect(&next).expect("detector works").len();
        sink.write_frame(&next).expect("sink works");
    }
    sink.finish().expect("finish works");

    assert_eq!(detections, 2);
    assert_eq!(sink.written, 2);
    assert!(sink.write_frame(&frame(2)).is_err());
}

#[test]
fn profile_and_event_hook_work_as_trait_objects() {
    let profile: Box<dyn Profile> = Box::new(FixedProfile(header().settings));
    let hook = RecordingHook::default();
    let as_dyn: &dyn EventHook = &hook;

    as_dyn
        .on_event(&PipelineEvent::Started {
            stage: Stage::Analyse,
        })
        .expect("hook works");

    assert_eq!(profile.id().as_str(), "default");
    assert_eq!(hook.events.lock().expect("not poisoned").len(), 1);
}

#[test]
fn text_classifier_returns_byte_ranges_not_text() {
    let mut classifier: Box<dyn TextClassifier> = Box::new(AtSignClassifier);

    let matches = classifier
        .classify("mail alice@example.com")
        .expect("classifies");

    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].entity_type(), EntityType::Email);
    assert_eq!(matches[0].byte_range(), 0..22);
}

#[test]
fn entity_match_rejects_empty_or_reversed_ranges() {
    assert!(EntityMatch::new(EntityType::Phone, 5, 5, conf(0.5)).is_err());
    assert!(EntityMatch::new(EntityType::Phone, 6, 5, conf(0.5)).is_err());
}

#[test]
fn frame_rejects_buffer_of_wrong_size() {
    let result = Frame::rgb24(0, common::nz(2), common::nz(2), vec![0; 11]);

    assert!(result.is_err());
}

#[test]
fn bounding_box_rejects_non_positive_size() {
    assert!(BoundingBox::new(0.0, 0.0, 0.0, 1.0).is_err());
    assert!(BoundingBox::new(0.0, 0.0, 1.0, f32::NAN).is_err());
}

#[test]
fn detection_rejects_entity_type_outside_text_pii() {
    let bbox = BoundingBox::new(0.0, 0.0, 1.0, 1.0).expect("valid box");

    let result = Detection::new(TrackClass::Plate, Some(EntityType::Email), bbox, conf(0.5));

    assert!(result.is_err());
}
