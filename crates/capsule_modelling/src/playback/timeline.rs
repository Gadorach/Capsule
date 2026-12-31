/// Frames of a movement in a second.
const FRAMES_PER_SECOND: f32 = 60.0;

/// Where a movement is, and whether it goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timeline {
    /// The frame it has reached.
    pub frame: f32,
    /// Its last frame.
    pub length: f32,
    /// Whether it goes on.
    pub is_playing: bool,
    /// Whether it starts again once it is over.
    pub repeats: bool,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            frame: 0.0,
            length: 0.0,
            is_playing: false,
            repeats: true,
        }
    }
}

impl Timeline {
    /// Takes another movement from its start.
    pub const fn take(&mut self, length: f32) {
        self.length = length;
        self.frame = 0.0;
    }

    /// Plays the movement, or stops it at the nearest whole frame.
    pub fn toggle(&mut self) {
        if self.is_playing {
            self.stop();
        } else {
            self.is_playing = true;
            if !self.repeats && self.frame >= self.length {
                self.frame = 0.0;
            }
        }
    }

    /// Stops the movement at the nearest whole frame, unless it is stopped already.
    pub fn stop(&mut self) {
        if self.is_playing {
            self.go_to(self.frame.round());
        }
    }

    /// Follows a movement whose length has changed.
    pub fn follow(&mut self, length: f32) {
        self.length = length;
        self.frame = self.frame.min(length);
        self.is_playing &= length > 0.0;
    }

    /// Goes to a frame, and stays there.
    pub fn go_to(&mut self, frame: f32) {
        self.is_playing = false;
        self.frame = frame.clamp(0.0, self.length.max(0.0));
    }

    /// Goes on for some time, in seconds.
    pub fn advance(&mut self, seconds: f32) {
        if !self.is_playing || self.length <= 0.0 {
            return;
        }
        self.frame += seconds * FRAMES_PER_SECOND;
        if self.frame > self.length {
            if self.repeats {
                self.frame %= self.length;
            } else {
                self.frame = self.length;
                self.is_playing = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movement_starts_again_or_stops_at_its_end() {
        let mut timeline = Timeline::default();
        timeline.take(30.0);
        timeline.advance(1.0);
        assert_eq!(timeline.frame, 0.0, "it does not play yet");
        timeline.toggle();
        timeline.advance(0.75);
        assert_eq!(timeline.frame, 15.0);
        timeline.repeats = false;
        timeline.advance(5.0);
        assert_eq!((timeline.frame, timeline.is_playing), (30.0, false));
        timeline.toggle();
        assert_eq!(timeline.frame, 0.0, "it plays from its start");
    }

    #[test]
    fn a_frame_beyond_the_end_is_the_last_one() {
        let mut timeline = Timeline::default();
        timeline.take(10.0);
        timeline.is_playing = true;
        timeline.go_to(50.0);
        assert_eq!((timeline.frame, timeline.is_playing), (10.0, false));
        timeline.go_to(-1.0);
        assert_eq!(timeline.frame, 0.0);
    }
}
