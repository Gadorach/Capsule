use capsule_modelling::outline::{OutlineNode, OutlineRow};
use egui::{
    Align, Atom, Button, Color32, Layout, Pos2, RichText, ScrollArea, Sense, Shape, Stroke, TextEdit, Ui,
    Vec2, vec2,
};

use super::NodeLabels;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::panel_look::Icon;

const ROW_HEIGHT: f32 = 20.0;
const INDENT: f32 = 13.0;
const ARROW_WIDTH: f32 = 14.0;
/// Half the size of the arrow of a branch.
const ARROW_REACH: f32 = 4.0;
/// Colours of the signs of the parts, the joints, the surfaces, the materials and the images.
const SIGN_COLOURS: [Color32; 5] = [
    Color32::from_rgb(236, 163, 74),
    Color32::from_rgb(126, 190, 255),
    Color32::from_rgb(104, 214, 160),
    Color32::from_rgb(240, 110, 120),
    Color32::from_rgb(200, 150, 240),
];

/// The tree of the model.
#[derive(Debug, Clone, Default)]
pub struct OutlinePanel {
    search: String,
    /// What was selected on the last picture.
    last: Option<OutlineNode>,
}

impl OutlinePanel {
    /// Draws the tree, whose lines select, open and hide what they show.
    pub fn show(&mut self, ui: &mut Ui, texts: &InterfaceTexts, opened: &mut OpenedModel) {
        let search = TextEdit::singleline(&mut self.search).hint_text(texts.interface("search"));
        ui.add(search.desired_width(f32::INFINITY));
        let selected = opened.selected();
        let is_new = selected != self.last;
        if let Some(node) = selected.filter(|_| is_new) {
            opened.outline.reveal(opened.session.document(), node);
        }
        let labels = NodeLabels {
            texts,
            document: opened.document(),
        };
        let wanted = self.search.trim().to_lowercase();
        let rows = if wanted.is_empty() {
            opened.outline.rows(opened.session.document())
        } else {
            let is_wanted = |node| labels.node(node).to_lowercase().contains(&wanted);
            opened.outline.found(opened.document(), &is_wanted)
        };
        let mut list = ScrollArea::vertical()
            .auto_shrink(false)
            .min_scrolled_height(0.0)
            .id_salt("outline");
        if is_new {
            let row = rows.iter().position(|row| Some(row.node) == selected);
            if let Some(row) = row {
                // Leaves some lines above the one that is selected.
                let above = row.saturating_sub(4) as f32;
                list = list.vertical_scroll_offset(above * (ROW_HEIGHT + ui.spacing().item_spacing.y));
            }
        }
        list.show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
            for row in rows.get(range).unwrap_or_default() {
                show_row(ui, (row, &rows), texts, opened);
            }
        });
        // A line that is clicked is already on the screen.
        self.last = opened.selected();
    }
}

/// Draws a line, `rows` being all of them.
fn show_row(
    ui: &mut Ui,
    (row, rows): (&OutlineRow, &[OutlineRow]),
    texts: &InterfaceTexts,
    opened: &mut OpenedModel,
) {
    let node = row.node;
    let is_selected = opened.session.state().nodes.has(node);
    let labels = NodeLabels {
        texts,
        document: opened.document(),
    };
    let label = labels.node(node);
    let shown = opened.shown.shows_node(opened.document(), node);
    let has_eye = matches!(
        node,
        OutlineNode::Part(_) | OutlineNode::Joint { .. } | OutlineNode::Surface(_)
    );
    ui.horizontal(|ui| {
        ui.set_height(ROW_HEIGHT);
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_space(row.depth as f32 * INDENT);
        if show_arrow(ui, row) {
            opened.outline.toggle(node);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(shown) = shown.filter(|_| has_eye) {
                let eye = if shown { Icon::Seen } else { Icon::Hidden };
                if eye.bare(ui).clicked() {
                    opened.shown.toggle(opened.session.document(), node);
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let sign = RichText::new(NodeLabels::sign(node)).color(SIGN_COLOURS[place(node)]);
                ui.label(sign);
                let label = RichText::new(label);
                let label = if shown == Some(false) { label.weak() } else { label };
                let width = ui.available_width();
                let button = Button::selectable(is_selected, (label, Atom::grow())).truncate();
                let line = ui.add(button.min_size(vec2(width, ROW_HEIGHT)));
                if line.clicked() {
                    let modifiers = ui.input(|input| input.modifiers);
                    if modifiers.shift {
                        opened.select_to(node, rows);
                    } else {
                        opened.select(Some(node), modifiers.command);
                    }
                }
                if line.double_clicked() && row.is_branch {
                    opened.outline.toggle(node);
                }
            });
        });
    });
}

/// Draws the arrow of a branch, and tells whether it is clicked.
fn show_arrow(ui: &mut Ui, row: &OutlineRow) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ARROW_WIDTH, ROW_HEIGHT), Sense::click());
    if !row.is_branch {
        return false;
    }
    let towards = |step: Vec2| -> Pos2 {
        let step = if row.is_open { vec2(-step.y, step.x) } else { step };
        rect.center() + step * ARROW_REACH
    };
    let corners = [vec2(-0.6, -1.0), vec2(1.0, 0.0), vec2(-0.6, 1.0)].map(towards);
    let colour = ui.style().interact(&response).fg_stroke.color;
    ui.painter()
        .add(Shape::convex_polygon(corners.into(), colour, Stroke::NONE));
    response.clicked()
}

/// Position of the colour of a node among those of the signs.
const fn place(node: OutlineNode) -> usize {
    match node {
        OutlineNode::Part(_) => 0,
        OutlineNode::Joint { .. } => 1,
        OutlineNode::Surface(_) => 2,
        OutlineNode::Material { .. } => 3,
        OutlineNode::Texture { .. } => 4,
    }
}
