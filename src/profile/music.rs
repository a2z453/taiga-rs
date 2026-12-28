//! A rolling envelope of the samples sent to the profile music sink.
use super::*;
use rodio::Source;
use std::sync::{Arc, Mutex};

const BARS: usize = 24;
type Envelope = Arc<Mutex<[f32; BARS]>>;
struct Meter<S> {
    audio: S,
    history: Envelope,
    count: usize,
    peak: f32,
    step: usize,
}
impl<S: Source<Item = i16>> Iterator for Meter<S> {
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        let sample = self.audio.next()?;
        self.peak = self.peak.max(sample.unsigned_abs() as f32 / 32768.);
        self.count += 1;
        if self.count >= self.step {
            if let Ok(mut bars) = self.history.try_lock() {
                bars.rotate_left(1);
                bars[BARS - 1] = self.peak;
            }
            self.peak = 0.;
            self.count = 0;
        }
        Some(sample)
    }
}
impl<S: Source<Item = i16>> Source for Meter<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.audio.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.audio.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.audio.sample_rate()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        self.audio.total_duration()
    }
}

pub(super) struct Player {
    pub sink: rodio::Sink,
    _output: rodio::OutputStream,
    history: Envelope,
}
impl Player {
    pub fn play(path: &str) -> Result<Self, String> {
        let (output, handle) = rodio::OutputStream::try_default().map_err(|e| e.to_string())?;
        let sink = rodio::Sink::try_new(&handle).map_err(|e| e.to_string())?;
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        let audio =
            rodio::Decoder::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
        let step = audio.sample_rate() as usize * audio.channels() as usize / 30;
        let history = Envelope::default();
        sink.set_volume(0.25);
        sink.append(Meter {
            audio,
            step,
            history: history.clone(),
            peak: 0.,
            count: 0,
        });
        Ok(Self {
            sink,
            _output: output,
            history,
        })
    }
    pub fn paint(&self, ui: &mut egui::Ui, ink: Color32) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(120., 32.), Sense::hover());
        if let Ok(bars) = self.history.try_lock() {
            for (i, peak) in bars.iter().enumerate() {
                let center = r.left_center() + Vec2::new(i as f32 * 5. + 2., 0.);
                ui.painter().rect_filled(
                    Rect::from_center_size(center, Vec2::new(3., 3. + peak.sqrt() * 28.)),
                    2,
                    ink,
                );
            }
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
}
