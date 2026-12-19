//! PLAY, SHIFT + PLAY, STOP and tap tempo (Workflow B).

use super::Control;
use super::record::Rec;
use crate::input::Button;
use crate::message::{MESSAGE_QUEUE, Message, MessageKind, VERSION_QUEUE, Version};
use crate::param::{COUNT_IN, TEMPO};
use crate::queue::Producer;
use crate::sequencer::Run;
use crate::store::Store;

/// The samples after which a tap starts the count again: 2 s.
const TAP_PAUSE: u64 = 96_000;

impl Control {
    /// PLAY at its press starts the current pattern from bar 1, with tick 0 at the press's sample
    /// and no lead, and while playing changes nothing but following (S7). SHIFT + PLAY starts from
    /// the start of the bar the step buttons show (`shown_bar`), and while playing jumps there at
    /// once with a new run anchored at the press (S8). Both follow the music from then on (S16).
    /// The control part's own sequencer plays the same run, and both go on from its count of times
    /// through at the press (`times`, S4). With REC armed and COUNT-IN at 1 bar the start counts
    /// in: the pattern starts a bar after the press; with COUNT-IN off REC turns on at the press.
    /// During the count-in both do nothing at all (S4), and neither does SHIFT +
    /// PLAY once the waiting switch is set (`switch_set`). A jump ends the held takes at the press
    /// (`end_takes`), as the new run's ticks do not continue the old one's (S11), and so every
    /// erase's removal goes up to the press (`end_erases`), while the erase goes on in the new run,
    /// removing at its end only what went silent there (`erase_on`, S9). A waiting pattern keeps
    /// waiting, its switch timed again from the new run (`requeue`, S5). The pattern the last
    /// switch ended is forgotten, as the sequencers forget the meter that ended (`ended`, S11).
    pub(super) fn play(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if self.player.counting_in(sample)
            || self.buttons.is_held(Button::Shift) && self.switch_set(sample)
        {
            return;
        }
        let start = if self.buttons.is_held(Button::Shift) {
            Some(self.shown_bar(sample))
        } else {
            self.player.run().is_none().then_some(0)
        };
        self.view.following = true;
        let Some(bar) = start else { return };
        let run = Run {
            anchor: sample,
            tick: u64::from(bar) * u64::from(self.project.signature.bar_ticks()),
            tempo: self.project.tempo,
        };
        let count_in = matches!(self.rec, Rec::Armed(_)) && self.settings.get(COUNT_IN.id) == 1;
        // Only a jump has takes and erases to end: while stopped none is held.
        // A held erase's removal goes up to the press, and it erases on from the jump's bar.
        self.end_takes(sample, versions, store);
        let erases = self.erases;
        self.end_erases(None, sample, true, messages);
        let times = self.player.times();
        self.send(
            sample,
            MessageKind::Play {
                run,
                count_in,
                times,
            },
            messages,
        );
        self.player.play(run, count_in, times, &store.reader());
        self.ended = None;
        if self.queued.is_some() {
            self.requeue(sample, messages);
        }
        self.erase_on(erases, sample);
        self.count_in_over(sample, versions, store);
    }

    /// STOP at its press: while playing the cursor stays on the bar the step buttons show
    /// (`shown_bar`, S16), the pattern stops, its sounding notes end with their own release and the
    /// preview plays on; while stopped every voice fades within one chunk and the preview stops
    /// (S9). The control part's own sequencer stops too, and REC turns off (S3), ending the held
    /// takes at the press (`end_takes`, S11). Playing, it ends every erase there (`end_erases`),
    /// and a waiting pattern takes over at once (`switched`, answer 1). Playing or stopped, every
    /// kept repeat ends in both parts, and its sources hold nothing (`drop_ended`, S15).
    pub(super) fn stop(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.rec = Rec::Off;
        self.end_takes(sample, versions, store);
        if self.player.run().is_some() {
            self.view.steps.bar = self.shown_bar(sample);
            self.end_erases(None, sample, true, messages);
            self.send(sample, MessageKind::Stop, messages);
            self.player.stop(|_| {});
            self.switched(sample, messages, versions, store);
        } else {
            self.send(sample, MessageKind::Silence, messages);
            self.player.end_repeats(false);
            self.previewing = false;
        }
        self.notes.drop_ended(&self.player);
    }

    /// A tap of OK on the tempo (S10, S11) counts its sample among the last 4, and one more than
    /// `TAP_PAUSE` after the one before starts the count again. From the second tap the tempo is
    /// the taps' average gap as a tempo, rounded half up to a tenth of a BPM, set as a turn of
    /// TEMPO sets it, and the cursor goes where that turn puts it (`reach`).
    pub(super) fn tap_tempo(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        if self.tapped > 0 && sample - self.taps[usize::from(self.tapped) - 1] > TAP_PAUSE {
            self.tapped = 0;
        }
        if usize::from(self.tapped) == self.taps.len() {
            self.taps.rotate_left(1);
            self.tapped -= 1;
        }
        self.taps[usize::from(self.tapped)] = sample;
        self.tapped += 1;
        if self.tapped > 1 {
            let span = (sample - self.taps[0]).max(1);
            self.set(
                TEMPO.id,
                // One tap per 28,800,000 samples (10 minutes) is a tenth of a BPM.
                ((2 * 28_800_000 * u64::from(self.tapped - 1) + span) / (2 * span) * 10)
                    // Within the tempo's range, so it fits.
                    .clamp(TEMPO.low as u64, TEMPO.high as u64) as i32,
                sample,
                messages,
            );
        }
        self.reach(0);
    }
}
