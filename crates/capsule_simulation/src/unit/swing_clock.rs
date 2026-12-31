use capsule_content::definition::borg::combat::SwingSpan;

/// What the volumes of a swing are timed with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SwingClock {
    /// Frames of the clip a unit plays.
    Frames(u32),
    /// Ticks since a projectile left.
    Ticks(u32),
}

impl SwingClock {
    /// Whether it is time for a volume to appear.
    pub(super) const fn starts(self, span: SwingSpan) -> bool {
        let (Self::Frames(now) | Self::Ticks(now)) = self;
        now >= span.starts_at
    }

    /// Whether the time of a volume that has appeared is over.
    pub(super) fn ends(self, span: SwingSpan) -> bool {
        span.ends_at.is_some_and(|end| match self {
            Self::Frames(frame) => frame > end,
            Self::Ticks(ticks) => ticks >= span.starts_at.saturating_add(end),
        })
    }
}
