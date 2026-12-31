use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use std::{error, io};

use tracing::{info, warn};

use super::super::usb::{UsbError, find};
use super::{AdapterLink, AdapterNews, AdapterPort, AdapterTrouble, SLOT_COUNT};
use crate::input::bindings::DeviceModel;

/// Name of the thread that reads the adapter.
const THREAD: &str = "gamepad adapter";
/// Time between two looks at the devices.
const PACE: Duration = Duration::from_secs(1);
/// Reports that are kept while the game is busy, about half a second of them.
const KEPT_REPORTS: usize = 64;
/// Time the first news can take, which is only long when there is an adapter.
const FIRST_NEWS: Duration = Duration::from_secs(1);

/// Reads the adapter in a thread of its own, whenever there is one.
#[derive(Debug)]
pub struct AdapterWatch {
    ends: Option<Ends>,
    thread: Option<JoinHandle<()>>,
}

/// What links the thread to the game.
#[derive(Debug)]
struct Ends {
    news: Receiver<AdapterNews>,
    orders: Sender<[bool; SLOT_COUNT]>,
}

impl AdapterWatch {
    /// Starts to look for one of the given adapters.
    ///
    /// # Errors
    /// Fails when the system refuses another thread.
    pub fn start(models: Vec<DeviceModel>) -> io::Result<Self> {
        let (sender, news) = mpsc::sync_channel(KEPT_REPORTS);
        let (orders, receiver) = mpsc::channel();
        let open = move || find(&models)?.first().map(AdapterLink::open).transpose();
        let work = move || watch(open, &sender, &receiver, PACE);
        let thread = thread::Builder::new().name(THREAD.to_owned()).spawn(work)?;
        Ok(Self {
            ends: Some(Ends { news, orders }),
            thread: Some(thread),
        })
    }

    /// Waits a little for what is first known of the adapter.
    pub fn first_news(&self) -> Option<AdapterNews> {
        self.ends.as_ref()?.news.recv_timeout(FIRST_NEWS).ok()
    }

    /// What has been learnt since the last call.
    pub fn news(&self) -> impl Iterator<Item = AdapterNews> {
        self.ends.iter().flat_map(|ends| ends.news.try_iter())
    }

    /// Turns the motors on or off.
    pub fn shake(&self, shaken: [bool; SLOT_COUNT]) {
        if let Some(ends) = &self.ends {
            // Nothing listens any more only when the thread has failed, which the log tells.
            let _ = ends.orders.send(shaken);
        }
    }
}

impl Drop for AdapterWatch {
    /// Waits for the thread, which stops the motors before it ends.
    fn drop(&mut self) {
        self.ends = None;
        if self.thread.take().is_some_and(|thread| thread.join().is_err()) {
            warn!("the reading of the adapter has failed");
        }
    }
}

/// Goes on until nobody wants the news any more.
fn watch<Port: AdapterPort>(
    mut open: impl FnMut() -> Result<Option<Port>, UsbError>,
    news: &SyncSender<AdapterNews>,
    orders: &Receiver<[bool; SLOT_COUNT]>,
    pace: Duration,
) {
    // What the game knows, once it has been told.
    let mut told = None;
    loop {
        let trouble = match open() {
            Ok(None) => None,
            Ok(Some(mut port)) => {
                info!("GameCube adapter opened");
                told = None;
                match exchange(&mut port, news, orders) {
                    Ok(()) => return,
                    Err(error) => info!(error = &error as &dyn error::Error, "GameCube adapter closed"),
                }
                None
            }
            Err(error) => {
                let trouble = if error.lacks_driver() {
                    AdapterTrouble::WithoutDriver
                } else {
                    AdapterTrouble::Unavailable
                };
                if told != Some(Some(trouble)) {
                    let error = &error as &dyn error::Error;
                    warn!(error, ?trouble, "the GameCube adapter cannot be used");
                }
                Some(trouble)
            }
        };
        if told != Some(trouble) {
            if news.send(AdapterNews::Away(trouble)).is_err() {
                return;
            }
            told = Some(trouble);
        }
        if let Err(RecvTimeoutError::Disconnected) = orders.recv_timeout(pace) {
            return;
        }
    }
}

/// Reads an adapter until nobody wants the news any more, the motors being stopped then.
///
/// # Errors
/// Fails when the adapter does not answer any more.
fn exchange(
    port: &mut impl AdapterPort,
    news: &SyncSender<AdapterNews>,
    orders: &Receiver<[bool; SLOT_COUNT]>,
) -> Result<(), UsbError> {
    loop {
        if let Some(report) = port.read()? {
            match news.try_send(AdapterNews::Report(report)) {
                // The next reports replace the one the game has no time for.
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => return port.shake([false; SLOT_COUNT]),
            }
        }
        match orders.try_recv() {
            Ok(shaken) => port.shake(shaken)?,
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return port.shake([false; SLOT_COUNT]),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use nusb::transfer::{Direction, TransferError};

    use super::*;
    use crate::input::gamepad::adapter::AdapterReport;

    const PACE: Duration = Duration::from_millis(1);
    /// Time after which nothing more is expected.
    const PATIENCE: Duration = Duration::from_secs(10);

    /// An adapter that gives some reports, then is unplugged or stays silent.
    struct FakeAdapter {
        reports: VecDeque<AdapterReport>,
        is_unplugged: bool,
        shaken: Sender<[bool; SLOT_COUNT]>,
    }

    impl AdapterPort for FakeAdapter {
        fn read(&mut self) -> Result<Option<AdapterReport>, UsbError> {
            let report = self.reports.pop_front();
            if report.is_none() && self.is_unplugged {
                return Err(UsbError::Transfer(TransferError::Disconnected));
            }
            thread::sleep(PACE);
            Ok(report)
        }

        fn shake(&mut self, shaken: [bool; SLOT_COUNT]) -> Result<(), UsbError> {
            self.shaken.send(shaken).expect("a test that listens");
            Ok(())
        }
    }

    fn report(place: usize) -> AdapterReport {
        let mut report = AdapterReport::default();
        report.controllers[place] = Some(Default::default());
        report
    }

    #[test]
    fn an_adapter_comes_goes_and_comes_back() {
        let (shaken, motors) = mpsc::channel();
        let adapter = |place, is_unplugged| FakeAdapter {
            reports: VecDeque::from([report(place)]),
            is_unplugged,
            shaken: shaken.clone(),
        };
        let direction = Direction::In;
        let mut looks = VecDeque::from([
            Ok(None),
            Ok(None),
            Err(UsbError::NoEndpoint { direction }),
            Err(UsbError::NoEndpoint { direction }),
            Ok(Some(adapter(0, true))),
            Ok(Some(adapter(2, false))),
        ]);
        let open = move || looks.pop_front().expect("no more than one adapter at a time");
        let (sender, news) = mpsc::sync_channel(KEPT_REPORTS);
        let (orders, receiver) = mpsc::channel();
        let thread = thread::spawn(move || watch(open, &sender, &receiver, PACE));

        let next = || news.recv_timeout(PATIENCE).expect("some news");
        assert_eq!(next(), AdapterNews::Away(None));
        assert_eq!(next(), AdapterNews::Away(Some(AdapterTrouble::Unavailable)));
        assert_eq!(next(), AdapterNews::Report(report(0)));
        assert_eq!(next(), AdapterNews::Away(None));
        assert_eq!(next(), AdapterNews::Report(report(2)));

        let wanted = [false, false, true, false];
        orders.send(wanted).expect("a thread that listens");
        assert_eq!(motors.recv_timeout(PATIENCE), Ok(wanted));
        drop(orders);
        thread.join().expect("a thread that ends");
        assert_eq!(motors.try_iter().last(), Some([false; SLOT_COUNT]));
    }

    #[test]
    fn the_first_news_do_not_wait_when_there_is_no_adapter() {
        let models = vec!["ffff:fffe".parse().expect("a device")];
        let watch = AdapterWatch::start(models).expect("a thread");
        assert_eq!(watch.first_news(), Some(AdapterNews::Away(None)));
        watch.shake([true; SLOT_COUNT]);
        assert_eq!(watch.news().count(), 0);
    }
}
