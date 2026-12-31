use capsule_content::definition::contents::ScreenGoal;
use egui::Ui;

use super::ContentsTools;

/// What a goal does, wherever it leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GoalKind {
    Open,
    Visit,
    Close,
    Quit,
}

impl GoalKind {
    /// All of them, with their texts.
    const ALL: [(Self, &'static str); 4] = [
        (Self::Open, "goal_open"),
        (Self::Visit, "goal_visit"),
        (Self::Close, "goal_close"),
        (Self::Quit, "quit"),
    ];

    const fn of(goal: &ScreenGoal) -> Self {
        match goal {
            ScreenGoal::Open { .. } => Self::Open,
            ScreenGoal::Visit { .. } => Self::Visit,
            ScreenGoal::Close => Self::Close,
            ScreenGoal::Quit => Self::Quit,
        }
    }
}

impl ContentsTools<'_> {
    /// Lets the player choose where something leads, the screens being given what they need to be opened alone.
    pub(super) fn show_goal(&self, ui: &mut Ui, salt: &str, goal: &mut ScreenGoal) {
        let before = GoalKind::of(goal);
        let mut kind = before;
        let kinds = GoalKind::ALL.map(|(kind, title)| (kind, self.texts.interface(title).to_owned()));
        let screens = self.things.screens.iter();
        let screens = screens.filter(|screen| !screen.preview.needs_game);
        let screens: Vec<_> = screens
            .map(|screen| (screen.id.clone(), screen.label.clone()))
            .collect();
        let led = goal.screen().cloned();
        let mut screen = led.clone();
        self.line(ui, "leads_to", |ui| self.choose(ui, salt, &kinds, &mut kind));
        if matches!(kind, GoalKind::Open | GoalKind::Visit) {
            screen = screen
                .take()
                .or_else(|| screens.first().map(|(id, _)| id.clone()));
            if let Some(screen) = &mut screen {
                self.line(ui, "screen", |ui| {
                    self.choose(ui, &format!("{salt} screen"), &screens, screen)
                });
            }
        }
        if kind == before && screen == led {
            return;
        }
        let arguments = || {
            let known = screen.as_ref().and_then(|screen| self.things.screen(screen));
            known
                .map(|screen| screen.preview.arguments.clone())
                .unwrap_or_default()
        };
        *goal = match (kind, screen.clone()) {
            (GoalKind::Open, Some(screen)) => ScreenGoal::Open {
                screen,
                arguments: arguments(),
            },
            (GoalKind::Visit, Some(screen)) => ScreenGoal::Visit {
                screen,
                arguments: arguments(),
            },
            (GoalKind::Quit, _) => ScreenGoal::Quit,
            (GoalKind::Open | GoalKind::Visit | GoalKind::Close, _) => ScreenGoal::Close,
        };
    }
}
