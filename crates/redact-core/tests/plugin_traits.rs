//! The plug-in traits can be implemented by simple test doubles, used as trait objects, and
//! run without allocating per frame.

mod common;

use std::io;

use common::{conf, header};
use redact_core::frame::{BoundingBox, Detection, Frame};
use redact_core::plugin::{
    Detector, EntityMatch, EventHook, FrameSource, OutputSink, PipelineEvent, PluginError, Profile,
    Stage, TextClassifier,
};
use redact_core::sidecar::{EntityType, ModelRef, ProfileId, Settings, SourceInfo, TrackClass};

const SECRET: &str = "alice@example.com";

/// Produces `remaining` grey 2x2 frames, writing into the caller's buffer.
struct GreySource {
    info: SourceInfo,
    next_index: u64,
    remaining: u64,
}

impl FrameSource for GreySource {
    fn source_info(&self) -> &SourceInfo {
        &self.info
    }

    fn next_frame(&mut self, frame: &mut Frame) -> Result<bool, PluginError> {
        if self.remaining == 0 {
            return Ok(false);
        }
        frame.reset(self.next_index, common::nz(2), common::nz(2))?;
        frame.data_mut().fill(128);
        self.next_index += 1;
        self.remaining -= 1;
        Ok(true)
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
            .map_err(|_| PluginError::Backend("hook lock poisoned"))?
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

    fn detect(&mut self, _frame: &Frame, out: &mut Vec<Detection>) -> Result<(), PluginError> {
        let bbox = BoundingBox::new(0.0, 0.0, 1.0, 1.0)?;
        out.push(Detection::new(TrackClass::Face, None, bbox, conf(0.9))?);
        Ok(())
    }
}

/// Reports the whole string as one e-mail match when it contains `@`.
struct AtSignClassifier;

impl TextClassifier for AtSignClassifier {
    fn entity_types(&self) -> &[EntityType] {
        &[EntityType::Email]
    }

    fn classify(&mut self, text: &str, out: &mut Vec<EntityMatch>) -> Result<(), PluginError> {
        if text.contains('@') {
            out.push(EntityMatch::new(
                EntityType::Email,
                0,
                text.len(),
                conf(1.0),
            )?);
        }
        Ok(())
    }
}

fn assert_send_sync<T: ?Sized + Send + Sync>() {}

#[test]
fn every_trait_object_is_send_and_sync() {
    assert_send_sync::<dyn FrameSource>();
    assert_send_sync::<dyn OutputSink>();
    assert_send_sync::<dyn Profile>();
    assert_send_sync::<dyn EventHook>();
    assert_send_sync::<dyn Detector>();
    assert_send_sync::<dyn TextClassifier>();
}

#[test]
fn pipeline_reuses_one_frame_buffer_and_one_detection_list() {
    let mut source: Box<dyn FrameSource> = Box::new(GreySource {
        info: header().source,
        next_index: 0,
        remaining: 3,
    });
    let mut detector: Box<dyn Detector> = Box::new(FixedDetector);
    let mut sink: Box<dyn OutputSink> = Box::new(CountingSink::default());
    let mut frame = Frame::blank_rgb24(common::nz(2), common::nz(2)).expect("valid frame");
    let buffer = frame.data().as_ptr();
    let mut detections = Vec::with_capacity(4);
    let mut total = 0;

    while source.next_frame(&mut frame).expect("source works") {
        detections.clear();
        detector
            .detect(&frame, &mut detections)
            .expect("detector works");
        total += detections.len();
        sink.write_frame(&frame).expect("sink works");
    }
    sink.finish().expect("finish works");

    assert_eq!(total, 3);
    assert_eq!(frame.index(), 2);
    assert_eq!(frame.data(), &[128; 12]);
    assert_eq!(frame.data().as_ptr(), buffer, "buffer was reallocated");
    assert!(sink.write_frame(&frame).is_err());
}

#[test]
fn frame_reset_keeps_the_size_invariant() {
    let mut frame = Frame::blank_rgb24(common::nz(4), common::nz(4)).expect("valid frame");

    frame
        .reset(9, common::nz(2), common::nz(3))
        .expect("smaller frame");

    assert_eq!(frame.index(), 9);
    assert_eq!(frame.data().len(), 2 * 3 * 3);
    assert_eq!(frame.data_mut().len(), 18);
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
    let mut matches = Vec::new();

    classifier
        .classify("mail alice@example.com", &mut matches)
        .expect("classifies");

    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].entity_type(), EntityType::Email);
    assert_eq!(matches[0].byte_range(), 0..22);
}

#[test]
fn io_errors_keep_only_their_kind() {
    let error = PluginError::from(io::Error::new(io::ErrorKind::BrokenPipe, SECRET));

    assert_eq!(error, PluginError::Io(io::ErrorKind::BrokenPipe));
    assert!(!error.to_string().contains(SECRET));
    assert!(!format!("{error:?}").contains(SECRET));
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn plugin_errors_are_clone_and_comparable() {
    let error = PluginError::Backend("onnx session");

    assert_eq!(error.clone(), error);
    assert_ne!(error, PluginError::Protocol("onnx session"));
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
