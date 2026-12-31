use capsule_content::definition::AwaitedUnits;
use capsule_model::scene::ScreenPart;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use fastrand::Rng;

use super::{BattleSeat, SeatControl, SeatOrder, SeatsOrder, TickInputs, ViewAim};
use crate::battle::camera::{CameraLook, CameraRig, PathCamera};
use crate::input::ControlPorts;

/// The views of a battle, the first one being the one of the first player.
#[derive(Debug, Clone)]
pub struct BattleSeats {
    rig: CameraRig,
    seats: Vec<BattleSeat>,
}

impl BattleSeats {
    /// Shares the screen between the borgs that start the battle, as many views being there as the players need.
    ///
    /// Whoever is there has the only view of a battle without any player, and nothing comes out of a battle without any borg.
    ///
    /// The views that another computer shows are followed all the same, since what they show can stop the battle.
    pub fn new(battle: &Battle, order: SeatsOrder) -> Option<Self> {
        let SeatsOrder {
            definition,
            shots,
            mut orders,
            opening,
            own_port,
        } = order;
        let is_player = |order: &&SeatOrder| order.control != SeatControl::Nobody;
        SeatOrder::settle(&mut orders);
        let players = orders.iter().filter(is_player).count();
        let parts = definition.layout(players.max(1)).parts;
        let mut parts: Vec<_> = parts.into_iter().map(ScreenPart::from).collect();
        if own_port.is_some() {
            // Each player has a view, those of the other computers taking no room on this one.
            parts.resize(parts.len().max(players), ScreenPart::WHOLE);
        }
        let shown = if own_port.is_some() { 1 } else { players.max(1) };
        let rig = CameraRig::new(definition, shots, shown);
        let units: Vec<UnitId> = battle.units().map(|(id, _)| id).collect();
        let views = SeatOrder::share(&orders, parts.len());
        let seats = parts.iter().zip(views).enumerate();
        let mut seats: Vec<BattleSeat> = seats
            .filter_map(|(view, (part, position))| {
                let position = position?;
                let unit = *units.get(position)?;
                Some(BattleSeat {
                    unit,
                    control: orders[position].control,
                    view,
                    part: Some(*part),
                    shown: unit,
                    camera: rig.behind(battle.unit(unit)?),
                    shot: None,
                    path: None,
                })
            })
            .collect();
        for seat in &mut seats {
            seat.open(battle, &rig, opening);
        }
        if seats.is_empty() {
            return None;
        }
        let mut seats = Self { rig, seats };
        if let Some(port) = own_port {
            seats.show_only(port);
        }
        Some(seats)
    }

    /// Shows the view of a player alone, or the one of the first player when this one has none.
    fn show_only(&mut self, port: usize) {
        let own = self.players().find(|seat| seat.control.ports().contains(&port));
        let Some(view) = own.or_else(|| self.first()).map(|seat| seat.view) else {
            return;
        };
        for seat in &mut self.seats {
            seat.part = (seat.view == view).then_some(ScreenPart::WHOLE);
        }
    }

    /// How the cameras follow the units.
    pub const fn rig(&self) -> &CameraRig {
        &self.rig
    }

    /// The views.
    pub fn all(&self) -> &[BattleSeat] {
        &self.seats
    }

    /// The view of the first player, in the order of the controllers.
    pub fn first(&self) -> Option<&BattleSeat> {
        self.players().min_by_key(|seat| seat.control)
    }

    /// The views of the players.
    fn players(&self) -> impl Iterator<Item = &BattleSeat> {
        self.seats
            .iter()
            .filter(|seat| seat.control != SeatControl::Nobody)
    }

    /// What the players give for the next tick, their views being where they are now.
    pub fn inputs(&self, controls: &ControlPorts) -> TickInputs {
        let aims = self.players().map(|seat| {
            let aim = ViewAim {
                heading: seat.heading(),
                keeps_target: seat.keeps_target(),
            };
            (seat.control, aim)
        });
        TickInputs {
            controls: *controls,
            aims: aims.collect(),
        }
    }

    /// What a unit is asked to do.
    pub fn command(&self, unit: UnitId, inputs: &TickInputs) -> UnitCommand {
        let seat = self.seats.iter().find(|seat| seat.unit == unit);
        seat.map_or_else(UnitCommand::default, |seat| inputs.command(seat.control))
    }

    /// Whether the player who has a unit does not hold their controller.
    pub fn is_left(&self, unit: UnitId, controls: &ControlPorts) -> bool {
        let seat = self.seats.iter().find(|seat| seat.unit == unit);
        seat.is_some_and(|seat| match seat.control {
            SeatControl::Port(port) => !controls.is_there(port),
            SeatControl::Anyone | SeatControl::Nobody => false,
        })
    }

    /// Follows the battle for one tick.
    ///
    /// The view of a player who is out shows the first player who is still there.
    pub fn advance(&mut self, battle: &Battle, chance: &mut Rng) {
        let players = self.players().filter(|seat| !battle.is_out(seat.unit));
        let still_there = players.min_by_key(|seat| seat.control).map(|seat| seat.unit);
        for seat in &mut self.seats {
            let other = still_there.filter(|_| battle.is_out(seat.unit));
            let shown = other.unwrap_or(seat.unit);
            seat.advance(battle, &self.rig, shown);
            seat.show_act(battle, &self.rig, chance);
            seat.follow_path(battle, &self.rig);
        }
    }

    /// Ends what the cameras show instead of the units, when a player can ask for it.
    pub fn leave_paths(&mut self) {
        let paths = self.seats.iter_mut().filter_map(|seat| seat.path.as_mut());
        paths.for_each(PathCamera::leave);
    }

    /// Whether the battle stands still while the cameras show something.
    pub fn stops_battle(&self) -> bool {
        self.paths().any(PathCamera::stops_battle)
    }

    /// How many cameras show something else than their units.
    pub fn watching(&self) -> usize {
        self.paths().filter(|path| !path.is_over()).count()
    }

    /// The units that wait for the end of what the cameras show.
    pub fn awaited(&self) -> AwaitedUnits {
        self.paths().map(PathCamera::awaited).max().unwrap_or_default()
    }

    /// The cameras that show something else than their units.
    fn paths(&self) -> impl Iterator<Item = &PathCamera> {
        self.seats.iter().filter_map(|seat| seat.path.as_ref())
    }

    /// Where the cameras are.
    pub fn looks(&self) -> Vec<CameraLook> {
        self.seats.iter().map(BattleSeat::look).collect()
    }
}
