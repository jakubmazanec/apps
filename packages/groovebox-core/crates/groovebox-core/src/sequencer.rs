use crate::dsp::osc::seed;
use crate::extras::{Extras, hit_velocity, plays};
use crate::input::PADS;
use crate::keys::Chord;
use crate::message::NoteId;
use crate::param::{ARP_MODE, KEY, RANGE, REPEAT_LENGTH, TEMPO};
use crate::project::pool::SoundNumber;
use crate::project::{FOUR_FOUR, Signature};
use crate::random::{Amounts, draw, shift, strayed};
use crate::repeat::{ARP_KEYS, REPEATS, RepeatChange, RepeatId, RepeatSettings, arp_step};
use crate::store::note::{Key, Note};
use crate::store::tree::Cursor;
use crate::store::{NoteReader, Tree};
use crate::swing::Swing;

/// The most pattern notes that sound at once (S24).
pub const SOUNDING: usize = 128;

/// The most erases the control part runs at once (S8).
pub const ERASES: usize = 16;

/// The pads' repeats come first among the repeats, the arpeggios after them.
const PAD_REPEATS: usize = 4 * PADS as usize;

/// Foundation's 48,000 samples × 60 seconds × 100 over 1,920 ticks a beat.
pub(crate) const SCALE: u64 = 150_000;

/// Sample `anchor` is tick `tick` of the run, counted from bar 1 of the first pass or from the
/// count-in bar before it (S4), at `tempo` hundredths of a BPM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub anchor: u64,
    pub tick: u64,
    pub tempo: u32,
}

impl Run {
    /// The sample of `tick`, the run's tick or later, rounded down (Foundation).
    pub fn sample(&self, tick: u64) -> u64 {
        self.anchor + (tick - self.tick) * SCALE / u64::from(self.tempo)
    }

    /// The first tick of the run whose sample is later than `sample`.
    pub fn first_tick_after(&self, sample: u64) -> u64 {
        sample.checked_sub(self.anchor).map_or(self.tick, |since| {
            self.tick + ((since + 1) * u64::from(self.tempo)).div_ceil(SCALE)
        })
    }
}

/// From run tick `tick`, the start of bar `bar`, the pattern loops `bars` bars of `signature`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meter {
    pub tick: u64,
    pub bar: u16,
    pub bars: u16,
    pub signature: Signature,
}

impl Meter {
    /// The pass of the pattern, counted from the one holding the meter's bar, and the bar and the
    /// place in it of `tick`, the meter's tick or later.
    fn locate(&self, tick: u64) -> (u64, u16, u32) {
        let (bar_ticks, since) = (u64::from(self.signature.bar_ticks()), tick - self.tick);
        let (bar, bars) = (
            u64::from(self.bar) + since / bar_ticks,
            u64::from(self.bars),
        );
        (bar / bars, (bar % bars) as u16, (since % bar_ticks) as u32)
    }

    /// A beat's ticks: a quarter in x/4 and an eighth in x/8 (S7).
    fn beat(&self) -> u64 {
        u64::from(self.signature.bar_ticks() / u32::from(self.signature.beats))
    }
}

/// A started note until its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sounding {
    pub id: NoteId,
    pub end: u64,
    pub track: u8,
    pub sound: SoundNumber,
    pub pitch: u8,
}

/// A note's start or end, or a beat, `first` at a bar's start (S7) and `count_in` in the bar
/// before the pattern's start (S4), or a note of a repeat's step: `note` at the grid position it
/// counts for, whose straight tick is `tick`, of the run or, stopped, counted from the repeat's
/// first step (S8), or a ratcheted note's later hit (S6). A `Start`'s `note` is the stored note as
/// its sound's random amounts changed it (Random S3) and carries its first hit's velocity, which a
/// Rising or Falling ratchet changes too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Start {
        id: NoteId,
        track: u8,
        note: Note,
    },
    Hit {
        id: NoteId,
        track: u8,
        sound: SoundNumber,
        pitch: u8,
        velocity: u8,
    },
    End(Sounding),
    Beat {
        first: bool,
        count_in: bool,
    },
    Repeated {
        id: NoteId,
        track: u8,
        note: Note,
        tick: u64,
    },
}

/// A ratcheted note's later hits, fixed in samples when it starts (S6).
#[derive(Clone, Copy)]
struct Hits {
    track: u8,
    sound: SoundNumber,
    pitch: u8,
    /// The stored note's pitch, which erases match (Random S4).
    stored: u8,
    velocity: u8,
    shape: u8,
    hits: u8,
    /// The hit that starts next, from 1.
    next: u8,
    /// The samples of the note's start and its end as heard, a sample a hit later at the least.
    start: u64,
    end: u64,
}

impl Hits {
    /// The sample hit `hit` (from 0) starts at, and the one before it ends at (S6).
    fn sample(&self, hit: u8) -> u64 {
        self.start + (self.end - self.start) * u64::from(hit) / u64::from(self.hits)
    }
}

/// A pattern note as it comes due: its place's straight tick, the tick it starts at as heard, the
/// ticks TIMING moved that by, 0 on its place, and its time through.
#[derive(Clone, Copy)]
struct Placed {
    track: u8,
    straight: u64,
    tick: u64,
    times: u32,
    note: Note,
    by: i64,
}

impl Placed {
    /// Whether `other` is this note on the same time through: after a change of length another
    /// bar's note can fall on its tick.
    fn is(&self, other: &Self) -> bool {
        self.track == other.track
            && self.straight == other.straight
            && self.note.key() == other.note.key()
    }
}

/// Where a note off its place is (Random S3): it waits to sound early, it sounded early and its
/// place has yet to pass, unless a switch comes first, or its place has passed and it waits to sound
/// late.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stray {
    Early,
    Sounded,
    Late,
}

/// A running repeat: whether it is kept, its velocity and the sample its count runs from: its first
/// step's, or its last step's since STOP or a tempo change while stopped, as the new first (S8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeating {
    pub kept: bool,
    pub velocity: u8,
    pub since: u64,
}

/// A running repeat (S5 to S9).
#[derive(Clone, Copy)]
struct Repeat {
    id: RepeatId,
    sound: SoundNumber,
    /// The key it started with: a pad's, or an arpeggio's first.
    key: Chord,
    kept: bool,
    velocity: u8,
    /// Its last step's sample, or its first's while that waits.
    sample: u64,
    /// The grid position its last step counted for, as heard and straight, in the run's ticks or,
    /// stopped, in `run`'s: none after PLAY until its next step (S7).
    last: Option<(u64, u64)>,
    /// Stopped, the run that times it, its ticks counted from its first step: anchored there, or
    /// at its last step since STOP or a tempo change while stopped, which is `Repeating::since`
    /// (S8).
    run: Run,
    /// The first step while it waits: its straight tick and the sample of its end.
    first: Option<(u64, u64)>,
    /// The low 32 bits of its first step's sample and the steps played so far, which STOP and a
    /// tempo change leave as they are, as they fix an arpeggio's order and Random's picks (S11,
    /// S12).
    begun: u32,
    steps: u32,
}

/// An erase of the notes of `sound` on `track`, of `pitch` or of every pitch: running, or ended and
/// skipping those due before the sample `until`.
#[derive(Clone, Copy)]
struct Erase {
    track: u8,
    sound: SoundNumber,
    pitch: Option<Chord>,
    until: Option<u64>,
}

/// A walk over a track's notes in time.
#[derive(Clone, Copy)]
struct Walk {
    /// At the note it passes next.
    cursor: Cursor,
    /// The pass of the pattern the cursor is in, from 0: the one holding the meter's bar.
    pass: u64,
    /// The straight tick and the note it passes next: none for a tree with no note inside the
    /// pattern.
    next: Option<(u64, Note)>,
}

impl Walk {
    const NONE: Self = Self {
        cursor: Cursor::END,
        pass: 0,
        next: None,
    };
}

/// A track's tree and where it plays.
#[derive(Clone, Copy)]
struct Track {
    tree: Tree,
    /// Passes each note on its place, where it starts unless TIMING moves it.
    walk: Walk,
    /// Goes ahead of `walk` to find the notes that start early (Random S3).
    ahead: Walk,
    swing: Swing,
    /// The straight tick after that of the last note `walk` passed in the run, 0 before any (S6).
    after: u64,
}

/// Walks the tracks' trees in time: starts their notes, ends them after their length and loops
/// the pattern.
pub struct Sequencer {
    /// None while stopped.
    run: Option<Run>,
    /// Takes over from its tick: none while stopped.
    waiting_run: Option<Run>,
    /// Stopped, its tick and bar are 0.
    meter: Meter,
    /// The count of the pass holding the meter's tick, from 1 (S4).
    times: u32,
    /// Takes over from its tick: none while stopped.
    waiting_meter: Option<Meter>,
    /// Waits in the waiting meter's place when that one takes over: none unless one waits.
    queued_meter: Option<Meter>,
    /// The meter of a waiting pattern, from its tick bar 1 of `bars`: none while none waits.
    switch: Option<Meter>,
    /// The waiting pattern's trees, which take over with `switch`.
    queued: [Tree; 4],
    /// The meter in force before the last switch or meter took over, which places the ticks from
    /// its own tick up to the one in force (S11): none after PLAY and STOP.
    previous: Option<Meter>,
    /// The trees a takeover replaced and the switch that replaced them, until `take_ended` (S15).
    ended: Option<([Tree; 4], Meter)>,
    tracks: [Track; 4],
    /// The tick of the next beat.
    beat: u64,
    /// The first tick whose notes are not yet due.
    due: u64,
    table: [Option<Sounding>; SOUNDING],
    /// The ratcheted notes' hits waiting to start (S8).
    hits: [Option<Hits>; SOUNDING],
    /// The pattern notes off their place (Random S3).
    off_place: [Option<(Placed, Stray)>; SOUNDING],
    /// How many notes `off_place` holds, so that an empty table is never searched.
    strays: usize,
    /// The notes started so far, which number the next.
    started: u32,
    /// Whether each track's notes start nothing as they come due.
    muted: [bool; 4],
    /// The erases running and those ended whose `until` it has not advanced to (S12).
    erases: [Option<Erase>; 2 * ERASES],
    /// Each repeat in `RepeatId` order: every pad's on every track, then each track's held and
    /// kept arpeggio.
    repeats: [Option<Repeat>; REPEATS],
    /// Each arpeggio's keys in the order pressed and how many it holds, in the order of `repeats`.
    arps: [([Chord; ARP_KEYS], u8); REPEATS - PAD_REPEATS],
    /// Each track's ARP_MODE, RANGE and REPEAT_LENGTH.
    settings: [RepeatSettings; 4],
    /// The latest tempo given, which times the repeats while stopped (S8).
    tempo: u32,
    /// The project's KEY and SCALE, which the pattern notes' pitches stray in (Random S3).
    key: u8,
    scale: u8,
    /// The latest sample advanced to: an earlier advance leaves it.
    advanced: u64,
}

impl Sequencer {
    /// Stopped, with a pattern of 1 bar of 4/4 and every track's tree empty.
    pub const fn new() -> Self {
        Self {
            run: None,
            waiting_run: None,
            meter: Meter {
                tick: 0,
                bar: 0,
                bars: 1,
                signature: FOUR_FOUR,
            },
            times: 1,
            waiting_meter: None,
            queued_meter: None,
            switch: None,
            queued: [Tree(None); 4],
            previous: None,
            ended: None,
            tracks: [Track {
                tree: Tree(None),
                walk: Walk::NONE,
                ahead: Walk::NONE,
                swing: Swing::NEW,
                after: 0,
            }; 4],
            beat: 0,
            due: 0,
            table: [None; SOUNDING],
            hits: [None; SOUNDING],
            off_place: [None; SOUNDING],
            strays: 0,
            started: 0,
            muted: [false; 4],
            erases: [None; 2 * ERASES],
            repeats: [None; REPEATS],
            arps: [([Chord::note(0); ARP_KEYS], 0); REPEATS - PAD_REPEATS],
            settings: [RepeatSettings {
                mode: ARP_MODE.default as u8,
                range: RANGE.default as u8,
                length: REPEAT_LENGTH.default as u8,
            }; 4],
            tempo: TEMPO.default as u32,
            key: KEY.default as u8,
            scale: crate::param::SCALE.default as u8,
            advanced: 0,
        }
    }

    /// Plays from `run`, starting or jumping: every note whose sample is the run's anchor or later
    /// is due. Notes sounding keep sounding, and the notes off their place are dropped (Random S3).
    /// The latest waiting meter takes over at once and a waiting run is dropped; every erase goes
    /// on in the new run, as it matches notes and not ticks, and a first PLAY finds none, as `stop`
    /// dropped them (S9). Without `count_in` tick 0 of the run is the start of bar 0; with it the
    /// beats start at the run's tick and the pattern one bar later, at bar `run.tick / bar_ticks`
    /// (S4). A waiting switch is dropped and the queued trees are kept (S5). Each repeat's next
    /// step is the first grid position whose sample comes after its last step's (S7), and the run's
    /// tempo is the latest (S8). The run plays on as time `times` through: 1, or on a jump the
    /// count at the press (`times`, S4).
    pub fn play(&mut self, run: Run, count_in: bool, times: u32, notes: &NoteReader<'_>) {
        // shortcut: an erase let go less than `EDIT_LEAD` before a jump keeps its sound silent in
        // the new run until its `until`, so a note its removal does not take can be silent once;
        // drop ended entries at `play` if that is heard
        self.run = Some(run);
        self.tempo = run.tempo;
        for repeat in self.repeats.iter_mut().flatten() {
            repeat.last = None;
        }
        self.waiting_run = None;
        self.switch = None;
        self.due = run.tick;
        self.drop_strayed(|_, _| true);
        // The run starts every track afresh: nothing from before it bounds a seek.
        for track in &mut self.tracks {
            (track.after, track.walk.next) = (0, None);
        }
        // A let, as the call borrows the whole sequencer.
        let latest = self
            .queued_meter
            .take()
            .or(self.waiting_meter)
            .unwrap_or(self.meter);
        let bar_ticks = u64::from(latest.signature.bar_ticks());
        let bar = run.tick / bar_ticks;
        let meter = Meter {
            tick: (bar + u64::from(count_in)) * bar_ticks,
            // A run starts in the pattern's first pass, so its bar fits.
            bar: bar as u16,
            ..latest
        };
        self.take(meter, run.tick.max(meter.tick), notes);
        self.times = times;
        self.previous = None;
        if count_in {
            self.beat = run.tick;
        }
    }

    /// Ends every sounding note and drops the hits to come (S8) and the notes off their place
    /// (Random S3), then stops. A waiting switch takes over at once with its trees, else the latest
    /// waiting meter does (answer 1); a waiting run is dropped and so is every erase (S9). Every
    /// kept repeat ends, and each held one counts on at the latest tempo from its last step as its
    /// new first (S8, S15).
    pub fn stop(&mut self, mut out: impl FnMut(Event)) {
        for sounding in self.table.iter_mut().filter_map(Option::take) {
            out(Event::End(sounding));
        }
        self.hits = [None; SOUNDING];
        self.drop_strayed(|_, _| true);
        self.end_repeats(false);
        for repeat in self.repeats.iter_mut().flatten() {
            repeat.run = Run {
                anchor: repeat.sample,
                tick: 0,
                tempo: self.tempo,
            };
            repeat.last = Some((0, 0));
        }
        self.run = None;
        self.waiting_run = None;
        self.erases = [None; 2 * ERASES];
        self.previous = None;
        if let Some(switch) = self.switch {
            self.take_queued(switch);
        }
        self.meter = Meter {
            tick: 0,
            bar: 0,
            // All are taken: `or`'s argument runs in any case.
            ..self
                .switch
                .take()
                .or(self.queued_meter.take())
                .or(self.waiting_meter.take())
                .unwrap_or(self.meter)
        };
    }

    /// While `muted`, the notes of `track` that come due start nothing and take no number: the
    /// notes passed meanwhile are not caught up after the unmute, not even one that would sound
    /// late (Random S3), and a note sounding keeps its end.
    pub fn mute(&mut self, track: u8, muted: bool) {
        self.muted[usize::from(track)] = muted;
    }

    pub fn swing(&self, track: u8) -> Swing {
        self.tracks[usize::from(track)].swing
    }

    /// Track `track` swings by `swing` from now on: the note it waits on starts at its new tick,
    /// at once if that has passed, its cursor stays and a note sounding keeps its end (S6). A note
    /// waiting to sound early strays again from its new tick, and one waiting to sound late keeps
    /// its tick (Random S3).
    pub fn set_swing(&mut self, track: u8, swing: Swing) {
        self.tracks[usize::from(track)].swing = swing;
        self.look_again(usize::from(track));
    }

    /// From now on the notes of `sound` on `track`, of `pitch` or of every pitch, start nothing and
    /// take no number as they come due, as a muted track's, until the erase ends (`end_erase`, S8).
    /// A full table drops the erase, so those notes play (S12).
    pub fn erase(&mut self, track: u8, sound: SoundNumber, pitch: Option<Chord>) {
        if let Some(slot) = self.erases.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(Erase {
                track,
                sound,
                pitch,
                until: None,
            });
        }
    }

    /// Ends the first running erase of `of`, or every running one with none: it skips its notes
    /// due before the sample `until` (S9).
    pub fn end_erase(&mut self, of: Option<(u8, SoundNumber, Option<Chord>)>, until: u64) {
        for erase in self.erases.iter_mut().flatten().filter(|erase| {
            erase.until.is_none()
                && of.is_none_or(|of| of == (erase.track, erase.sound, erase.pitch))
        }) {
            erase.until = Some(until);
            if of.is_some() {
                break;
            }
        }
    }

    /// Takes `change` of repeat `id` at `sample` (S5 to S9, S14, S15). A start's first step
    /// sounds at `sample` and ends where its grid position's would: playing the position nearest
    /// the tick of `heard` as the track's swing hears it, stopped its own first (S7, S8, S9).
    pub fn repeat(&mut self, sample: u64, id: RepeatId, change: RepeatChange) {
        let (index, track) = (order(id), usize::from(id.track()));
        if let RepeatChange::Start {
            sound,
            key,
            velocity,
            kept,
            heard,
        } = change
            && self.repeats[index].is_none()
        {
            let (swing, run) = (
                self.tracks[track].swing,
                Run {
                    anchor: sample,
                    tick: 0,
                    tempo: self.tempo,
                },
            );
            let ((heard, straight), at, timing) = match self.run {
                Some(playing) => {
                    let heard = self.snap(self.tick_at(heard), swing);
                    (
                        (heard, self.straight_tick(heard, swing)),
                        self.tick_at(sample),
                        playing,
                    )
                }
                None => ((0, 0), 0, run),
            };
            self.repeats[index] = Some(Repeat {
                id,
                sound,
                key,
                kept,
                velocity,
                sample,
                last: Some((heard, straight)),
                run,
                first: Some((straight, self.step_end(timing, at, straight, track))),
                begun: sample as u32,
                steps: 0,
            });
            if let Some(arp) = index.checked_sub(PAD_REPEATS) {
                self.arps[arp].0[0] = key;
                self.arps[arp].1 = 1;
            }
            return;
        }
        let Some(repeat) = &mut self.repeats[index] else {
            return;
        };
        match change {
            RepeatChange::Start { kept, .. } => repeat.kept |= kept,
            RepeatChange::Key { key, down } => {
                let Some((keys, held)) = index
                    .checked_sub(PAD_REPEATS)
                    .map(|arp| &mut self.arps[arp])
                else {
                    return;
                };
                let count = usize::from(*held);
                if down {
                    // A kept arpeggio's key pressed again joins again, so its keys can outnumber
                    // the sources, which `ARP_KEYS` has room for: a key past that is left out.
                    if let Some(free) = keys.get_mut(count) {
                        *free = key;
                        *held += 1;
                    }
                } else if let Some(at) = keys[..count].iter().position(|&pressed| pressed == key) {
                    keys.copy_within(at + 1..count, at);
                    *held -= 1;
                }
                if *held == 0 {
                    self.repeats[index] = None;
                }
            }
            RepeatChange::Velocity(velocity) => repeat.velocity = velocity,
            RepeatChange::End => self.repeats[index] = None,
        }
    }

    pub fn repeating(&self, id: RepeatId) -> Option<Repeating> {
        self.repeats[order(id)].map(|repeat| Repeating {
            kept: repeat.kept,
            velocity: repeat.velocity,
            since: repeat.run.anchor,
        })
    }

    /// An arpeggio's keys in the order pressed, or a pad repeat's one: none while it does not run.
    pub fn repeat_keys(&self, id: RepeatId) -> &[Chord] {
        let index = order(id);
        match (&self.repeats[index], index.checked_sub(PAD_REPEATS)) {
            (None, _) => &[],
            (Some(repeat), None) => core::slice::from_ref(&repeat.key),
            (Some(_), Some(arp)) => &self.arps[arp].0[..usize::from(self.arps[arp].1)],
        }
    }

    pub fn repeat_settings(&self, track: u8) -> RepeatSettings {
        self.settings[usize::from(track)]
    }

    /// Track `track`'s repeats take `settings` from their next step.
    pub fn set_repeat(&mut self, track: u8, settings: RepeatSettings) {
        self.settings[usize::from(track)] = settings;
    }

    /// The latest tempo is `tempo`: stopped, each repeat counts on at it from its last step (S8).
    pub fn set_tempo(&mut self, tempo: u32) {
        self.tempo = tempo;
        if self.run.is_none() {
            for repeat in self.repeats.iter_mut().flatten() {
                if let Some((heard, _)) = repeat.last {
                    repeat.run = Run {
                        anchor: repeat.sample,
                        tick: heard,
                        tempo,
                    };
                }
            }
        }
    }

    /// The project's KEY is `key` for the notes that start from now on.
    pub fn set_key(&mut self, key: u8) {
        self.key = key;
    }

    /// The project's SCALE is `scale` for the notes that start from now on.
    pub fn set_scale(&mut self, scale: u8) {
        self.scale = scale;
    }

    /// Ends every repeat with `all`, else every kept one (S15).
    pub fn end_repeats(&mut self, all: bool) {
        for repeat in &mut self.repeats {
            repeat.take_if(|repeat| all || repeat.kept);
        }
    }

    /// Ends every repeat of `sound` (S15).
    pub fn forget_sound(&mut self, sound: SoundNumber) {
        for repeat in &mut self.repeats {
            repeat.take_if(|repeat| repeat.sound == sound);
        }
    }

    /// The sample of the next repeat step, playing or stopped.
    pub fn next_repeat(&self) -> Option<u64> {
        self.next_step().map(|(_, (sample, ..))| sample)
    }

    /// Track `track` plays `tree` from its first note not yet due, so no note starts twice: one
    /// that sounded early only passes its place, and one waiting to sound late still does
    /// (Random S3).
    pub fn switch(&mut self, track: u8, tree: Tree, notes: &NoteReader<'_>) {
        self.tracks[usize::from(track)].tree = tree;
        // In the count-in nothing is due before the pattern's start.
        self.seek(usize::from(track), self.due.max(self.meter.tick), notes);
    }

    /// Stopped, the pattern takes `meter`'s bars and signature at once. Playing, `meter` waits for
    /// its tick, replacing a waiting one with the same tick or queueing behind one with an earlier
    /// tick, and every track then goes on from its bar; one whose tick has passed takes over at
    /// once from where the music is, so nothing before that starts (S14) but the notes waiting to
    /// sound late (Random S3).
    pub fn meter(&mut self, meter: Meter, notes: &NoteReader<'_>) {
        if self.run.is_none() {
            self.meter = Meter {
                tick: 0,
                bar: 0,
                ..meter
            };
        } else if meter.tick < self.due {
            self.take(meter, self.due, notes);
        } else if self
            .waiting_meter
            .is_some_and(|waiting| waiting.tick < meter.tick)
        {
            // The player took the waiting one at its sample, which the audio part has not reached
            // (S19).
            self.queued_meter = Some(meter);
        } else {
            self.waiting_meter = Some(meter);
        }
    }

    /// Playing, `meter` waits to take over at its tick with the queued trees; none drops it and
    /// keeps the trees. Stopped it is never sent (S1).
    pub fn queue(&mut self, meter: Option<Meter>) {
        self.switch = meter;
    }

    /// The waiting pattern's track `track` takes `tree`.
    pub fn queue_tree(&mut self, track: u8, tree: Tree) {
        self.queued[usize::from(track)] = tree;
    }

    pub fn queued_tree(&self, track: u8) -> Tree {
        self.queued[usize::from(track)]
    }

    /// The tick of the waiting switch.
    pub fn switch_tick(&self) -> Option<u64> {
        self.switch.map(|meter| meter.tick)
    }

    /// The trees the last takeover replaced and the switch that replaced them, once.
    pub fn take_ended(&mut self) -> Option<([Tree; 4], Meter)> {
        self.ended.take()
    }

    /// Playing, `run` takes over at its tick, replacing a waiting one; one whose tick has passed
    /// takes over at once, and the notes and beats already given are not given again. Its tempo is
    /// the latest (S8). Stopped, nothing.
    pub fn retime(&mut self, run: Run) {
        if self.run.is_some() {
            self.tempo = run.tempo;
            self.waiting_run = Some(run);
            self.take_passed_run();
        }
    }

    /// While playing, the run that goes on at `tempo` from the first tick after `sample`, counting
    /// a waiting run (S2).
    pub fn retimed(&self, sample: u64, tempo: u32) -> Run {
        let run = self
            .run
            .expect("a tempo change retimes only a playing sequencer (S2)");
        let tick = self.first_tick_after(run, sample);
        Run {
            anchor: self.sample(run, tick),
            tick,
            tempo,
        }
    }

    /// The tick of the bar line where a change from `sample` takes hold, and the bar that starts
    /// there, which may be the pattern's bars: the latest waiting meter's tick, else the first bar
    /// line whose sample is `sample` or later (S13, S14). During the count-in that is the
    /// pattern's start and its bar (S4). Only while playing.
    pub fn next_bar_line(&self, sample: u64) -> (u64, u16) {
        let run = self
            .run
            .expect("a change waits for a bar line only while playing (S13)");
        let Meter {
            tick,
            bar,
            signature,
            ..
        } = self.meter;
        let bar_ticks = u64::from(signature.bar_ticks());
        let line = self.queued_meter.or(self.waiting_meter).map_or_else(
            || {
                let since = self.first_tick_after(run, sample - 1).saturating_sub(tick);
                tick + since.div_ceil(bar_ticks) * bar_ticks
            },
            |meter| meter.tick,
        );
        (
            line,
            if line == tick {
                bar
            } else {
                self.meter_at(line - 1).locate(line - 1).1 + 1
            },
        )
    }

    /// The tick where the music next starts its pattern's bar 1 at `sample` or later, counting the
    /// waiting meters; during the count-in the pattern's start. Only while playing (S3, S4).
    pub fn next_start(&self, sample: u64) -> u64 {
        let from = self.due_tick(sample);
        if from < self.meter.tick {
            return self.meter.tick;
        }
        // Under `meter` from `from` or its tick: that tick if it starts bar 1, else the next pass.
        let start = |meter: Meter| {
            let tick = from.max(meter.tick);
            match meter.locate(tick) {
                (_, 0, 0) => tick,
                (pass, ..) => {
                    meter.tick
                        + ((pass + 1) * u64::from(meter.bars) - u64::from(meter.bar))
                            * u64::from(meter.signature.bar_ticks())
                }
            }
        };
        [self.waiting_meter, self.queued_meter]
            .into_iter()
            .flatten()
            .fold(start(self.meter), |next, meter| {
                if meter.tick <= next {
                    start(meter)
                } else {
                    next
                }
            })
    }

    /// Every event due by `until`, in sample order: at one sample ends before starts (S14), and
    /// tracks in order, with the beat between them (S7). A waiting meter takes over at its tick
    /// before the events there, a waiting switch before that with the queued trees, dropping the
    /// waiting meters (S4), and a waiting run maps the ticks from its own on; a note's end goes
    /// by the run of its start, so a note sounding when a run takes over keeps its end. A note
    /// starts at its tick as its track's swing hears it and ends at its straight end as heard, a
    /// tick after its start at the least (S4), and its velocity, pitch and length stray within its
    /// sound's `amounts` first (Random S3). Timing moves its start and its end together, early or
    /// late, but never before the meter in force's tick, nor does a note of a waiting switch or
    /// meter sound before that takes over. A note that sounds early, silent or not, only passes its
    /// place, though a new pattern's note there sounds, and one silent on its place does not sound
    /// late either. Then nothing at `until` or before is due again, and an `until` earlier than the
    /// one before leaves due what was. Each start takes the next number with the top bit set (S24);
    /// a full table first ends the note that ends soonest. A muted track's notes only pass
    /// (`mute`), and so do those of a running erase and those of an ended one due before its
    /// `until`, which goes once its `until` is at or before the sample advanced to (S12), and those
    /// whose condition does not play on the time through of their tick (S5). The repeats' steps
    /// come too, playing or stopped, each after the rest at its sample and in `RepeatId` order
    /// (S10). A ratcheted note's first hit is its start, and its later hits come at the samples
    /// split from its start to its end as heard when it started, each a start of its own on its
    /// track before the track's pattern notes, those off their place first; one that would only
    /// pass drops the note's later hits (S6, S8).
    pub fn advance(
        &mut self,
        until: u64,
        notes: &NoteReader<'_>,
        amounts: impl Fn(SoundNumber) -> Amounts,
        mut out: impl FnMut(Event),
    ) {
        let run = self.run;
        // The first tick not due by `until`.
        let next_due = run.map(|run| self.first_tick_after(run, until));
        loop {
            if let Some(due) = next_due {
                self.look_ahead(due, notes, &amounts);
            }
            let end = self.soonest();
            let start = run.and_then(|run| {
                let takeover = self.takeover();
                let on_place = self.tracks.iter().enumerate().filter_map(|(t, track)| {
                    Some((None, self.placed(t, track.walk.pass, track.walk.next?)))
                });
                let off_place = self
                    .off_place
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, entry)| Some((slot, entry.as_ref()?)))
                    .take(self.strays)
                    .filter(|(_, (placed, stray))| match stray {
                        Stray::Early => placed.straight < takeover,
                        Stray::Sounded => false,
                        Stray::Late => true,
                    })
                    // No key for each entry, as every round of a busy batch searches the table.
                    .min_by(|(_, (a, _)), (_, (b, _))| {
                        a.tick
                            .max(self.due)
                            .cmp(&b.tick.max(self.due))
                            .then_with(|| {
                                (a.track, a.straight, a.note.key()).cmp(&(
                                    b.track,
                                    b.straight,
                                    b.note.key(),
                                ))
                            })
                    })
                    .map(|(slot, &(placed, stray))| {
                        // One whose tick has passed when an edit or a turn of SWING or GRID brings
                        // it or a dropped switch frees it is due at once.
                        let tick = placed.tick.max(self.due);
                        let by = placed.by + (tick - placed.tick) as i64;
                        (Some((slot, stray)), Placed { tick, by, ..placed })
                    });
                // A track's notes off their place go before the one on its place, in the pattern's
                // order, however the time is cut up.
                off_place
                    .into_iter()
                    .chain(on_place)
                    .min_by_key(|(_, placed)| (placed.tick, placed.track))
                    .map(|(slot, placed)| (self.sample(run, placed.tick), slot, placed, run))
            });
            let hit = self
                .hits
                .iter()
                .enumerate()
                .filter_map(|(slot, hits)| {
                    let hits = (*hits)?;
                    Some((hits.sample(hits.next), usize::from(hits.track), slot, hits))
                })
                .min_by_key(|&(sample, t, ..)| (sample, t));
            let step = self.next_step();
            let before_step = |sample: u64| step.is_none_or(|(_, (step, ..))| sample <= step);
            let due = |meter: &Meter| {
                run.is_some_and(|run| {
                    let sample = self.sample(run, meter.tick);
                    sample <= until && before_step(sample)
                }) && meter.tick <= self.beat
                    && start.is_none_or(|(_, _, placed, _)| meter.tick <= placed.tick)
            };
            if let Some(switch) = self.switch.filter(due) {
                self.take_queued(switch);
                self.switch = None;
                self.queued_meter = None;
                self.take(switch, switch.tick, notes);
                self.times = 1;
                continue;
            }
            if let Some(meter) = self.waiting_meter.filter(due) {
                self.take(meter, meter.tick, notes);
                continue;
            }
            let beat = run.map(|run| self.sample(run, self.beat));
            match (end, start, hit) {
                (Some((slot, sounding)), start, hit)
                    if sounding.end <= until
                        && beat.is_none_or(|beat| sounding.end <= beat)
                        && start.is_none_or(|(sample, ..)| sounding.end <= sample)
                        && hit.is_none_or(|(sample, ..)| sounding.end <= sample)
                        && before_step(sounding.end) =>
                {
                    self.table[slot] = None;
                    out(Event::End(sounding));
                }
                _ if beat.is_some_and(|beat| {
                    beat <= until
                        && start.is_none_or(|(sample, ..)| beat <= sample)
                        && hit.is_none_or(|(sample, ..)| beat <= sample)
                        && before_step(beat)
                }) =>
                {
                    let count_in = self.beat < self.meter.tick;
                    out(Event::Beat {
                        first: if count_in {
                            self.meter.tick - self.beat
                                == u64::from(self.meter.signature.bar_ticks())
                        } else {
                            self.meter.locate(self.beat).2 == 0
                        },
                        count_in,
                    });
                    self.beat += self.meter.beat();
                }
                // A track's hits before its pattern note (S8).
                (_, start, Some((sample, t, slot, mut hits)))
                    if sample <= until
                        && before_step(sample)
                        && start.is_none_or(|(start, _, placed, _)| {
                            (sample, t) <= (start, usize::from(placed.track))
                        }) =>
                {
                    self.hits[slot] = None;
                    if !self.silent(t, hits.sound, hits.stored, sample) {
                        let id = self.start_note(
                            hits.sample(hits.next + 1),
                            hits.track,
                            hits.sound,
                            hits.pitch,
                            &mut out,
                        );
                        out(Event::Hit {
                            id,
                            track: hits.track,
                            sound: hits.sound,
                            pitch: hits.pitch,
                            velocity: hit_velocity(hits.velocity, hits.hits, hits.shape, hits.next),
                        });
                        hits.next += 1;
                        self.hits[slot] = (hits.next < hits.hits).then_some(hits);
                    }
                }
                (_, Some((sample, slot, placed, run)), _)
                    if sample <= until && before_step(sample) =>
                {
                    let sounds = if let Some((slot, stray)) = slot {
                        // An early one stays until its place passes, silent or not.
                        let sounded = stray == Stray::Early;
                        self.off_place[slot] = sounded.then_some((placed, Stray::Sounded));
                        self.strays -= usize::from(!sounded);
                        true
                    } else {
                        let sounded = self.drop_strayed(|other, stray| {
                            stray == Stray::Sounded && other.is(&placed)
                        });
                        let (t, by) = (usize::from(placed.track), self.shift(&placed, &amounts));
                        let late = !sounded
                            && by > 0
                            && !self.silent(t, placed.note.sound, placed.note.pitch, sample)
                            && self.stray(
                                Placed {
                                    tick: placed.tick + by as u64,
                                    by,
                                    ..placed
                                },
                                Stray::Late,
                            );
                        let track = &mut self.tracks[t];
                        track.after = placed.straight + 1;
                        notes.advance(&mut track.walk.cursor);
                        Self::find_next(&mut track.walk, track.tree, self.meter, notes);
                        !sounded && !late
                    };
                    if sounds {
                        self.sound(run, placed, &amounts, &mut out);
                    }
                }
                // A note of each pitch the step plays, which takes a number and a slot of the
                // table as a pattern note does, on a muted track and under an erase too (S9).
                _ => match step {
                    Some((index, (sample, straight, heard))) if sample <= until => {
                        let mut repeat = self.repeats[index].expect("only a running repeat steps");
                        let track = repeat.id.track();
                        let end = match repeat.first.take() {
                            Some((_, end)) => end,
                            None => {
                                repeat.last = Some((heard, straight));
                                repeat.sample = sample;
                                self.step_end(
                                    self.run.unwrap_or(repeat.run),
                                    heard,
                                    straight,
                                    usize::from(track),
                                )
                            }
                        };
                        let step = repeat.steps;
                        repeat.steps = step.wrapping_add(1);
                        self.repeats[index] = Some(repeat);
                        let pitches: u128 = match index.checked_sub(PAD_REPEATS) {
                            None => repeat
                                .key
                                .pitches()
                                .fold(0, |pitches, pitch| pitches | 1 << pitch),
                            Some(_) => arp_step(
                                self.repeat_keys(repeat.id),
                                self.settings[usize::from(track)],
                                step,
                                seed(repeat.begun.wrapping_add(step)),
                            ),
                        };
                        let (bar, place) = self.place(straight).unwrap_or((0, 0));
                        for pitch in (0..128).filter(|&pitch| pitches >> pitch & 1 == 1) {
                            let id = self.start_note(end, track, repeat.sound, pitch, &mut out);
                            out(Event::Repeated {
                                id,
                                track,
                                note: Note {
                                    bar,
                                    place: place as u16,
                                    length: self.step_length(usize::from(track)),
                                    sound: repeat.sound,
                                    pitch,
                                    velocity: repeat.velocity,
                                    curve: None,
                                    extras: Extras::NEW,
                                },
                                tick: straight,
                            });
                        }
                    }
                    _ => break,
                },
            }
        }
        if let Some(due) = next_due {
            self.due = self.due.max(due);
            self.take_passed_run();
            // The walk never comes to a note that an edit or a change of length took away since it
            // sounded early: its entry goes once the walk and the music are past its place, heard
            // less than a grid step late.
            let passed = self.tracks.each_ref().map(|track| {
                track
                    .walk
                    .next
                    .map_or(u64::MAX, |(straight, _)| straight)
                    .min(self.due.saturating_sub(u64::from(track.swing.grid)))
            });
            self.drop_strayed(|placed, stray| {
                stray == Stray::Sounded && placed.straight < passed[usize::from(placed.track)]
            });
        }
        self.advanced = self.advanced.max(until);
        for slot in &mut self.erases {
            slot.take_if(|erase| erase.until.is_some_and(|ended| ended <= until));
        }
    }

    pub fn run(&self) -> Option<Run> {
        self.run
    }

    /// The count of times through of the last tick played, 1 while stopped (S4).
    pub fn times(&self) -> u32 {
        self.run
            .map_or(1, |_| self.times_at(self.due.saturating_sub(1)))
    }

    /// The tree track `track` plays.
    pub fn tree(&self, track: u8) -> Tree {
        self.tracks[usize::from(track)].tree
    }

    pub fn sounding(&self) -> impl Iterator<Item = &Sounding> {
        self.table.iter().flatten()
    }

    /// While playing, the bar and the place in it where the music is at `sample`: the tick before
    /// the first after `sample`, within the pattern, counting the waiting meters and run.
    /// `sample` is that of the last advance or later, so the meter in force holds it, or it is in
    /// the count-in, where the music stands at the pattern's start (answer 2).
    pub fn at(&self, sample: u64) -> Option<(u16, u32)> {
        let tick = self.first_tick_after(self.run?, sample).saturating_sub(1);
        self.place(tick.max(self.meter.tick))
    }

    /// Playing, whether the tick at `sample` is in the count-in, before the meter in force's tick
    /// (S4).
    pub fn counting_in(&self, sample: u64) -> bool {
        self.run.is_some() && self.tick_at(sample) < self.meter.tick
    }

    /// While playing, the last tick whose sample is `sample` or earlier, counting a waiting run;
    /// the run's tick for a sample before its anchor.
    pub fn tick_at(&self, sample: u64) -> u64 {
        let run = self.run.expect("only a playing sequencer has ticks");
        self.first_tick_after(run, sample)
            .saturating_sub(1)
            .max(run.tick)
    }

    /// While playing, the first tick whose sample is `sample` or later, counting a waiting run; the
    /// run's tick for a sample at or before its anchor.
    pub fn due_tick(&self, sample: u64) -> u64 {
        let run = self.run.expect("only a playing sequencer has ticks");
        sample
            .checked_sub(1)
            .map_or(run.tick, |before| self.first_tick_after(run, before))
    }

    /// While playing, the sample of `tick`, the run's tick or later, counting a waiting run.
    pub fn sample_at(&self, tick: u64) -> u64 {
        self.sample(self.run.expect("only a playing sequencer has ticks"), tick)
    }

    /// The nearest position of `swing`'s grid to `tick` as heard, counted from the start of the bar
    /// that holds it and returned as heard: the next bar's start counts, the later position at
    /// exactly half (S10, S7). The bar of a tick in the count-in is counted back from the meter in
    /// force's tick. A tick whose bar would start before tick 0 stays as it is.
    pub fn snap(&self, tick: u64, swing: Swing) -> u64 {
        let Some((from, bar, swing)) = self.bar_at(tick, swing) else {
            return tick;
        };
        // A place is less than its bar's ticks, so it fits.
        let (since, grid) = ((tick - from) as u32, swing.grid);
        let step = since / grid * grid;
        // A swung step heard after `since` is a pair's second, so its pair's start is heard before.
        let before = if swing.swung(step, bar) <= since {
            step
        } else {
            step - grid
        };
        let (before, next) = (
            swing.swung(before, bar),
            swing.swung((before + grid).min(bar), bar),
        );
        from + u64::from(if since - before < next - since {
            before
        } else {
            next
        })
    }

    /// `tick` as heard with `swing`: its bar's start plus `swing.swung` of its place, the bar found
    /// as `snap` finds it. A tick whose bar would start before tick 0 stays as it is.
    pub fn swung_tick(&self, tick: u64, swing: Swing) -> u64 {
        self.bar_at(tick, swing).map_or(tick, |(from, bar, swing)| {
            // A place is less than its bar's ticks, so it fits.
            from + u64::from(swing.swung((tick - from) as u32, bar))
        })
    }

    /// The first straight tick heard at `tick` or later with `swing`: its bar's start plus
    /// `swing.straight` of its place, the bar found as `snap` finds it. A tick whose bar would
    /// start before tick 0 stays as it is.
    pub fn straight_tick(&self, tick: u64, swing: Swing) -> u64 {
        self.bar_at(tick, swing).map_or(tick, |(from, bar, swing)| {
            // A place is less than its bar's ticks, so it fits.
            from + u64::from(swing.straight((tick - from) as u32, bar))
        })
    }

    /// The start and the ticks of the bar that holds `tick`, by the meter that holds it, and
    /// `swing` there, counted back from the meter in force's tick for a tick before it, which is in
    /// the count-in and so straight (S9): none for a bar that would start before tick 0.
    fn bar_at(&self, tick: u64, swing: Swing) -> Option<(u64, u32, Swing)> {
        let meter = self.meter_at(tick);
        let bar = meter.signature.bar_ticks();
        let ticks = u64::from(bar);
        Some(match tick.checked_sub(meter.tick) {
            Some(since) => (meter.tick + since / ticks * ticks, bar, swing),
            None => (
                meter
                    .tick
                    .checked_sub((meter.tick - tick).div_ceil(ticks) * ticks)?,
                bar,
                Swing {
                    percent: 50,
                    ..swing
                },
            ),
        })
    }

    /// The bar and the place of `tick` in the pattern, counting the waiting switch and meters and
    /// the one that ended last, on across passes: none before the pattern's start or that one's
    /// tick (S10, S11).
    pub fn place(&self, tick: u64) -> Option<(u16, u32)> {
        (tick >= self.previous.unwrap_or(self.meter).tick).then(|| {
            let (_, bar, place) = self.meter_at(tick).locate(tick);
            (bar, place)
        })
    }

    /// While playing and advanced to `sample`, whether it is in the first half of the beat it is
    /// in, the count-in's beats included (answer 3).
    pub fn beat_on(&self, sample: u64) -> bool {
        // The beat it is in started a beat of the meter in force before the next one.
        self.tick_at(sample) + self.meter.beat() / 2 < self.beat
    }

    /// The meter that holds `tick`, counting the waiting switch ahead of the waiting meters, which
    /// it drops, and the one that ended last; the meter in force for a tick before them all.
    fn meter_at(&self, tick: u64) -> Meter {
        [
            self.switch,
            self.queued_meter,
            self.waiting_meter,
            Some(self.meter),
            self.previous,
        ]
        .into_iter()
        .flatten()
        .find(|meter| meter.tick <= tick)
        .unwrap_or(self.meter)
    }

    /// The sample of `tick`, `run`'s tick or later, with a waiting run from its tick on.
    fn sample(&self, run: Run, tick: u64) -> u64 {
        self.run_at(run, tick).sample(tick)
    }

    /// The run that times `tick`, `run`'s tick or later: a waiting run from its tick on.
    fn run_at(&self, run: Run, tick: u64) -> Run {
        self.waiting_run
            .filter(|waiting| waiting.tick <= tick)
            .unwrap_or(run)
    }

    /// The first tick whose sample is later than `sample`, with a waiting run from its tick on.
    fn first_tick_after(&self, run: Run, sample: u64) -> u64 {
        let tick = run.first_tick_after(sample);
        self.waiting_run
            .filter(|waiting| waiting.tick <= tick)
            .map_or(tick, |waiting| waiting.first_tick_after(sample))
    }

    /// A waiting run whose tick has passed takes over.
    fn take_passed_run(&mut self) {
        if let Some(run) = self.waiting_run.take_if(|run| run.tick < self.due) {
            self.run = Some(run);
        }
    }

    /// The queued trees take over with `switch`, and the ones they replace wait for `take_ended`.
    /// Their notes that sounded early are forgotten, so the new ones all sound (Random S3).
    fn take_queued(&mut self, switch: Meter) {
        self.drop_strayed(|_, stray| stray == Stray::Sounded);
        self.ended = Some((self.tracks.map(|track| track.tree), switch));
        for (track, tree) in self
            .tracks
            .iter_mut()
            .zip(core::mem::replace(&mut self.queued, [Tree(None); 4]))
        {
            track.tree = tree;
        }
    }

    /// `meter` takes over and the queued meter waits in place of the waiting one; the tracks and
    /// the beats go on from tick `from`, the meter's tick or later, and the notes waiting to sound
    /// late keep their ticks (Random S3). One after the meter in force's tick carries the count of
    /// times through on, adding 1 when it starts at bar 0 (S4).
    fn take(&mut self, meter: Meter, from: u64, notes: &NoteReader<'_>) {
        if meter.tick > self.meter.tick {
            self.times = self.times_at(meter.tick - 1) + u32::from(meter.bar == 0);
        }
        self.previous = Some(self.meter);
        self.meter = meter;
        self.waiting_meter = self.queued_meter.take();
        self.beat = meter.tick + (from - meter.tick).div_ceil(meter.beat()) * meter.beat();
        for track in 0..self.tracks.len() {
            self.seek(track, from, notes);
        }
    }

    /// The count of times through of the pass holding `tick` under the meter in force, the
    /// count-in's being that of the pattern's start (S4).
    fn times_at(&self, tick: u64) -> u32 {
        self.times + self.meter.locate(tick.max(self.meter.tick)).0 as u32
    }

    /// Puts track `t` at its first note heard at tick `from` or later, the meter's tick or later
    /// (S5), but past the notes it passed and not past the one it waits on, which a swing changed
    /// since may hear on the other side of `from` (S6). It looks for early notes again from there
    /// (`look_again`).
    fn seek(&mut self, t: usize, from: u64, notes: &NoteReader<'_>) {
        let place = self.meter.locate(from).2;
        let track = &mut self.tracks[t];
        let (pass, bar, place) = self.meter.locate(
            (from - u64::from(place)
                + u64::from(
                    track
                        .swing
                        .straight(place, self.meter.signature.bar_ticks()),
                ))
            .min(track.walk.next.map_or(u64::MAX, |(straight, _)| straight))
            .max(track.after),
        );
        track.walk.pass = pass;
        track.walk.cursor = notes.seek(track.tree, Key::at(bar, place as u16));
        Self::find_next(&mut track.walk, track.tree, self.meter, notes);
        self.look_again(t);
    }

    /// Track `t` looks for the notes that start early again, from the one it waits on: those that
    /// wait to are found anew, and one that sounded early stays known (Random S3).
    fn look_again(&mut self, t: usize) {
        self.drop_strayed(|placed, stray| stray == Stray::Early && usize::from(placed.track) == t);
        self.tracks[t].ahead = self.tracks[t].walk;
    }

    /// Finds `walk`'s next note in `tree` from its cursor, past the notes outside their bar or the
    /// pattern of `meter`. At the pattern's end it goes on into the next pass once, so a tree with
    /// no note inside the pattern has none.
    fn find_next(walk: &mut Walk, tree: Tree, meter: Meter, notes: &NoteReader<'_>) {
        let (bar_ticks, bars) = (u64::from(meter.signature.bar_ticks()), meter.bars);
        let mut wrapped = false;
        walk.next = loop {
            match notes.peek(&walk.cursor) {
                Some(note) if note.bar < bars && u64::from(note.place) < bar_ticks => {
                    // The cursor's pass holds the meter's bar, so this note is not before it.
                    break Some((
                        meter.tick
                            + (walk.pass * u64::from(bars) + u64::from(note.bar)
                                - u64::from(meter.bar))
                                * bar_ticks
                            + u64::from(note.place),
                        note,
                    ));
                }
                Some(note) if note.bar < bars => {
                    walk.cursor = notes.seek(tree, Key::at(note.bar + 1, 0));
                }
                _ if wrapped => break None,
                _ => {
                    walk.pass += 1;
                    walk.cursor = notes.seek(tree, Key::at(0, 0));
                    wrapped = true;
                }
            }
        };
    }

    /// The note `next` of a walk of track `t` in its pass `pass`, on its place.
    fn placed(&self, t: usize, pass: u64, (straight, note): (u64, Note)) -> Placed {
        Placed {
            track: t as u8,
            straight,
            // A swing turned down can hear it before the first tick not yet due (S6).
            tick: self
                .swung_tick(straight, self.tracks[t].swing)
                .max(self.due),
            times: self.times + pass as u32,
            note,
            by: 0,
        }
    }

    /// The ticks TIMING moves `placed`, negative for early (Random S3).
    fn shift(&self, placed: &Placed, amounts: &impl Fn(SoundNumber) -> Amounts) -> i64 {
        let Placed {
            track, times, note, ..
        } = *placed;
        i64::from(shift(
            draw(times, track, note, note.pitch),
            amounts(note.sound).timing,
            self.tracks[usize::from(track)].swing.grid,
        ))
    }

    /// The tick of the waiting switch or meter that takes over first, past every tick with none.
    fn takeover(&self) -> u64 {
        [self.switch, self.waiting_meter]
            .into_iter()
            .flatten()
            .map(|meter| meter.tick)
            .fold(u64::MAX, u64::min)
    }

    /// Puts the notes that sound early before tick `due` in the table (Random S3): TIMING moves a
    /// note at most half a grid step, so each track looks that far past `due`, but not past the
    /// tick of a waiting switch or meter, whose notes come with it. None sounds before the meter in
    /// force's tick.
    fn look_ahead(
        &mut self,
        due: u64,
        notes: &NoteReader<'_>,
        amounts: &impl Fn(SoundNumber) -> Amounts,
    ) {
        let takeover = self.takeover();
        for t in 0..self.tracks.len() {
            let Track { walk, swing, .. } = &self.tracks[t];
            let Some((waits, _)) = walk.next else {
                continue;
            };
            let grid = u64::from(swing.grid);
            // The note it waits on is heard less than a grid step late and goes before any that
            // sounds after that, so a long advance does not fill the table with notes far ahead.
            let end = (due.min(waits + grid) + grid / 2).min(takeover);
            while let Some(next) = self.tracks[t]
                .ahead
                .next
                .filter(|&(straight, _)| straight < end)
            {
                let placed = self.placed(t, self.tracks[t].ahead.pass, next);
                let shift = self.shift(&placed, amounts);
                if shift < 0
                    && !self
                        .off_place
                        .iter()
                        .flatten()
                        .take(self.strays)
                        .any(|(other, stray)| *stray == Stray::Sounded && other.is(&placed))
                {
                    let tick = placed
                        .tick
                        .saturating_add_signed(shift)
                        .max(self.meter.tick);
                    self.stray(
                        Placed {
                            tick,
                            by: tick as i64 - placed.tick as i64,
                            ..placed
                        },
                        Stray::Early,
                    );
                }
                let track = &mut self.tracks[t];
                notes.advance(&mut track.ahead.cursor);
                Self::find_next(&mut track.ahead, track.tree, self.meter, notes);
            }
        }
    }

    /// Puts `placed` in the table of notes off their place, or gives false when that is full.
    fn stray(&mut self, placed: Placed, stray: Stray) -> bool {
        // shortcut: a note that comes while `SOUNDING` others are off their place sounds on its
        // place, give the table more entries if that is heard
        let Some(free) = self.off_place.iter_mut().find(|slot| slot.is_none()) else {
            return false;
        };
        *free = Some((placed, stray));
        self.strays += 1;
        true
    }

    /// Takes the notes that `drops` picks out of the table of notes off their place, and gives
    /// whether there were any.
    fn drop_strayed(&mut self, drops: impl Fn(&Placed, Stray) -> bool) -> bool {
        let before = self.strays;
        for slot in self
            .off_place
            .iter_mut()
            .filter(|slot| slot.is_some())
            .take(before)
        {
            if slot
                .take_if(|(placed, stray)| drops(placed, *stray))
                .is_some()
            {
                self.strays -= 1;
            }
        }
        self.strays < before
    }

    /// Plays `placed` as its sound's `amounts` change it (Random S3), its hits after the first
    /// waiting in the table, unless the stored note only passes (`silent`) or its condition does
    /// not play.
    fn sound(
        &mut self,
        run: Run,
        placed: Placed,
        amounts: &impl Fn(SoundNumber) -> Amounts,
        out: &mut impl FnMut(Event),
    ) {
        let Placed {
            track,
            straight,
            tick,
            times,
            note: stored,
            by,
        } = placed;
        let timing = self.run_at(run, tick);
        let sample = timing.sample(tick);
        let own = draw(times, track, stored, stored.pitch);
        if self.silent(usize::from(track), stored.sound, stored.pitch, sample)
            || !plays(stored.extras.condition, times, own % 100)
        {
            return;
        }
        let note = strayed(
            stored,
            amounts(stored.sound),
            own,
            draw(times, track, stored, 0),
            self.key,
            self.scale,
        );
        let hits = Hits {
            track,
            sound: note.sound,
            pitch: note.pitch,
            stored: stored.pitch,
            velocity: note.velocity,
            shape: note.extras.shape,
            hits: note.extras.hits,
            next: 1,
            start: sample,
            end: timing
                .sample(
                    self.swung_tick(
                        straight + u64::from(note.length),
                        self.tracks[usize::from(track)].swing,
                    )
                    .saturating_add_signed(by)
                    .max(tick + 1),
                )
                .max(sample + u64::from(note.extras.hits)),
        };
        let id = self.start_note(hits.sample(1), track, note.sound, note.pitch, out);
        out(Event::Start {
            id,
            track,
            note: Note {
                velocity: hit_velocity(note.velocity, hits.hits, hits.shape, 0),
                ..note
            },
        });
        // shortcut: a ratcheted note that starts while `SOUNDING` others wait plays its first hit
        // only, give the table more entries if that is heard
        if hits.hits > 1
            && let Some(free) = self.hits.iter_mut().find(|slot| slot.is_none())
        {
            *free = Some(hits);
        }
    }

    /// Whether a note of `sound` stored at `pitch` due on track `t` at `sample` only passes: the
    /// track is muted, or an erase of it runs or ended after `sample` (S12).
    fn silent(&self, t: usize, sound: SoundNumber, pitch: u8, sample: u64) -> bool {
        self.muted[t]
            || self.erases.iter().flatten().any(|erase| {
                usize::from(erase.track) == t
                    && erase.sound == sound
                    && erase.pitch.is_none_or(|chord| chord.contains(pitch))
                    && erase.until.is_none_or(|ended| sample < ended)
            })
    }

    /// The slot of the table and the note that ends soonest, the lowest track first at one
    /// sample.
    fn soonest(&self) -> Option<(usize, Sounding)> {
        self.table
            .iter()
            .enumerate()
            .filter_map(|(slot, sounding)| Some((slot, (*sounding)?)))
            .min_by_key(|(_, sounding)| (sounding.end, sounding.track))
    }

    /// Puts a note of `sound` at `pitch` on `track` ending at the sample `end` in the table, with
    /// the next number with the top bit set (S24); a full table first ends the note that ends
    /// soonest.
    fn start_note(
        &mut self,
        end: u64,
        track: u8,
        sound: SoundNumber,
        pitch: u8,
        out: &mut impl FnMut(Event),
    ) -> NoteId {
        if let Some((slot, sounding)) = self
            .soonest()
            .filter(|_| self.table.iter().all(Option::is_some))
        {
            self.table[slot] = None;
            out(Event::End(sounding));
        }
        let id = NoteId(0x8000_0000 | self.started);
        self.started += 1;
        *self
            .table
            .iter_mut()
            .find(|slot| slot.is_none())
            .expect("a full table has just ended a note") = Some(Sounding {
            id,
            end,
            track,
            sound,
            pitch,
        });
        id
    }

    /// The repeats' next step, the earliest and at one sample the first in `RepeatId` order (S10):
    /// its repeat's place in `repeats`, its sample and the grid position it counts for, straight
    /// and as heard. A repeat's first step sounds at once. Each next one falls on the first grid
    /// position heard after the last step's whose sample has not passed, past the last step's own
    /// position, which a swing turned up hears later; after PLAY on the first whose sample comes
    /// after the last step's (S7, S8).
    fn next_step(&self) -> Option<(usize, (u64, u64, u64))> {
        self.repeats
            .iter()
            .enumerate()
            .filter_map(|(index, repeat)| {
                let repeat = repeat.as_ref()?;
                if let Some((straight, _)) = repeat.first {
                    return Some((index, (repeat.sample, straight, straight)));
                }
                let swing = self.tracks[usize::from(repeat.id.track())].swing;
                let timing = self.run.unwrap_or(repeat.run);
                let due = if self.run.is_some() {
                    self.due
                } else {
                    self.first_tick_after(timing, self.advanced)
                };
                let (mut straight, mut heard) = self.next_grid(
                    repeat
                        .last
                        .map_or_else(
                            || self.first_tick_after(timing, repeat.sample),
                            |(heard, _)| heard + 1,
                        )
                        .max(due),
                    swing,
                );
                if repeat.last.is_some_and(|(_, last)| straight <= last) {
                    (straight, heard) = self.next_grid(heard + 1, swing);
                }
                Some((index, (self.sample(timing, heard), straight, heard)))
            })
            .min_by_key(|&(index, (sample, ..))| (sample, index))
    }

    /// The end of a step of track `track`'s repeat that starts at tick `at` of `timing` and counts
    /// for the straight grid position `straight`: its length after that position as heard, a tick
    /// after `at` at the least, by the run of its start (S9).
    fn step_end(&self, timing: Run, at: u64, straight: u64, track: usize) -> u64 {
        let (swing, end) = (
            self.tracks[track].swing,
            straight + u64::from(self.step_length(track)),
        );
        let heard = self
            .repeat_bar(end, swing)
            .map_or(end, |(from, bar, swing)| {
                // A place is less than its bar's ticks, so it fits.
                from + u64::from(swing.swung((end - from) as u32, bar))
            });
        self.run_at(timing, at).sample(heard.max(at + 1))
    }

    /// The straight ticks a step of track `track`'s repeats sounds: LENGTH of its grid (S9).
    fn step_length(&self, track: usize) -> u32 {
        self.tracks[track].swing.grid * u32::from(self.settings[track].length) / 100
    }

    /// The bar that holds `tick` of the repeats' ticks and `swing` there: playing as `bar_at`
    /// finds it, stopped the pair of grid steps that holds it, counted from the repeat's first
    /// step (S8).
    fn repeat_bar(&self, tick: u64, swing: Swing) -> Option<(u64, u32, Swing)> {
        if self.run.is_some() {
            return self.bar_at(tick, swing);
        }
        let pair = 2 * swing.grid;
        Some((tick / u64::from(pair) * u64::from(pair), pair, swing))
    }

    /// The first position of `swing`'s grid heard at `tick` of the repeats' ticks or later,
    /// straight and as heard, counted from the start of the bar that holds it as `snap` counts:
    /// the next bar's start when none is left in it (S7, S8).
    fn next_grid(&self, tick: u64, swing: Swing) -> (u64, u64) {
        self.repeat_bar(tick, swing)
            .map_or((tick, tick), |(from, bar, swing)| {
                // A place is less than its bar's ticks, so it fits.
                let since = (tick - from) as u32;
                let step = since / swing.grid * swing.grid;
                let place = if swing.swung(step, bar) >= since {
                    step
                } else {
                    (step + swing.grid).min(bar)
                };
                (
                    from + u64::from(place),
                    from + u64::from(swing.swung(place, bar)),
                )
            })
    }
}

/// Its place in `RepeatId` order among the repeats.
fn order(id: RepeatId) -> usize {
    match id {
        RepeatId::Pad { track, pad } => usize::from(track * PADS + pad),
        RepeatId::Arp { track, kept } => PAD_REPEATS + usize::from(2 * track + u8::from(kept)),
    }
}

impl Default for Sequencer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::in_scale;
    use crate::store::{NoteRam, Store};
    use core::cmp::Reverse;
    use std::vec::Vec;

    const RUN: Run = Run {
        anchor: 0,
        tick: 0,
        tempo: 12_000,
    };

    const FOUR_BARS: Meter = Meter {
        tick: 0,
        bar: 0,
        bars: 4,
        signature: FOUR_FOUR,
    };

    /// From bar 1 at tick 7,680 on, 4 bars of 3/4.
    const THREE_FOUR: Meter = Meter {
        tick: 7_680,
        bar: 1,
        bars: 4,
        signature: Signature { beats: 3, unit: 4 },
    };

    /// A start of a track at a place, a later hit of a track or an end at its sample.
    #[derive(Debug, PartialEq)]
    enum Heard {
        Start(u8, u16),
        Hit(u8),
        End(u64),
    }

    struct Rig<'a> {
        store: Store<'a>,
        notes: NoteReader<'a>,
        sequencer: Sequencer,
        /// Every sound's.
        amounts: Amounts,
    }

    impl<'a> Rig<'a> {
        /// A sequencer playing `track` on track 0 from `RUN`.
        fn new(ram: &'a NoteRam, track: impl IntoIterator<Item = Note>) -> Self {
            Self::with(
                ram,
                Meter {
                    bars: 1,
                    ..FOUR_BARS
                },
                track,
            )
        }

        /// A sequencer given `meter` while stopped, then playing `track` on track 0 from `RUN`.
        #[allow(unsafe_code)]
        fn with(ram: &'a NoteRam, meter: Meter, track: impl IntoIterator<Item = Note>) -> Self {
            // SAFETY: the rig is the only store and the only reader.
            let (store, notes) = unsafe { (ram.store(), ram.reader()) };
            let mut rig = Self {
                store,
                notes,
                sequencer: Sequencer::new(),
                amounts: Amounts::NONE,
            };
            rig.sequencer.meter(meter, &rig.notes);
            rig.switch(0, track);
            rig.sequencer.play(RUN, false, 1, &rig.notes);
            rig
        }

        /// The rig counting in from run tick `tick` at sample 0 instead.
        fn counting_in(mut self, tick: u64) -> Self {
            self.sequencer
                .play(Run { tick, ..RUN }, true, 1, &self.notes);
            self
        }

        /// The rig with track 0 swung by `SWUNG`.
        fn swung(mut self) -> Self {
            self.sequencer.set_swing(0, SWUNG);
            self
        }

        /// The rig stopped.
        fn stopped(mut self) -> Self {
            self.sequencer.stop(|_| {});
            self
        }

        /// Track 0 seeks again from the first tick not yet due: sent `[step(0), step(1)]` again
        /// or, with `meter`, given the meter in force again, whose tick has passed.
        fn seek_again(&mut self, meter: bool) {
            if meter {
                self.sequencer.meter(self.sequencer.meter, &self.notes);
            } else {
                self.switch(0, [step(0), step(1)]);
            }
        }

        /// Track `track` plays a held tree of `notes`.
        fn switch(&mut self, track: u8, notes: impl IntoIterator<Item = Note>) {
            let tree = notes
                .into_iter()
                .fold(Tree(None), |tree, note| self.store.insert(tree, note).0);
            self.store.hold(tree);
            self.sequencer.switch(track, tree, &self.notes);
        }

        fn events(&mut self, until: u64) -> Vec<Event> {
            let mut events = Vec::new();
            self.sequencer.advance(
                until,
                &self.notes,
                |_| self.amounts,
                |event| events.push(event),
            );
            events
        }

        /// The starts, hits and ends by `until`, without the beats.
        fn heard(&mut self, until: u64) -> Vec<Heard> {
            self.events(until)
                .into_iter()
                .filter_map(|event| match event {
                    Event::Start { track, note, .. } => Some(Heard::Start(track, note.place)),
                    Event::Hit { track, .. } => Some(Heard::Hit(track)),
                    Event::End(sounding) => Some(Heard::End(sounding.end)),
                    Event::Beat { .. } | Event::Repeated { .. } => None,
                })
                .collect()
        }

        /// The starts by `until`: each one's track, sound, pitch and place.
        fn starts(&mut self, until: u64) -> Vec<(u8, u32, u8, u16)> {
            self.events(until)
                .into_iter()
                .filter_map(|event| match event {
                    Event::Start { track, note, .. } => {
                        Some((track, note.sound.0, note.pitch, note.place))
                    }
                    Event::Hit { .. }
                    | Event::End(_)
                    | Event::Beat { .. }
                    | Event::Repeated { .. } => None,
                })
                .collect()
        }

        /// Each `Start`'s and `Hit`'s sample and velocity by `until`, advancing `by` samples at a
        /// time from the latest sample advanced to.
        fn hits(&mut self, until: u64, by: u64) -> Vec<(u64, u8)> {
            (self.sequencer.advanced..=until)
                .step_by(by as usize)
                .flat_map(|sample| {
                    self.events(sample)
                        .into_iter()
                        .filter_map(move |event| match event {
                            Event::Start { note, .. } => Some((sample, note.velocity)),
                            Event::Hit { velocity, .. } => Some((sample, velocity)),
                            Event::End(_) | Event::Beat { .. } | Event::Repeated { .. } => None,
                        })
                })
                .collect()
        }

        /// Each `Start` by `until` with its sample, advancing 32 samples at a time, as the audio
        /// part does, from the latest sample advanced to.
        fn sounded(&mut self, until: u64) -> Vec<(u64, Note)> {
            (self.sequencer.advanced..=until)
                .step_by(32)
                .flat_map(|sample| {
                    self.events(sample)
                        .into_iter()
                        .filter_map(move |event| match event {
                            Event::Start { note, .. } => Some((sample, note)),
                            Event::Hit { .. }
                            | Event::End(_)
                            | Event::Beat { .. }
                            | Event::Repeated { .. } => None,
                        })
                })
                .collect()
        }

        /// Track 0 seeks as a new version of it makes it.
        fn edit(&mut self) {
            self.sequencer.seek(0, self.sequencer.due, &self.notes);
        }

        /// The repeat steps by `until`, each advanced to at its own sample (`next_repeat`): each
        /// one's sample, place, length and velocity.
        fn steps(&mut self, until: u64) -> Vec<(u64, u16, u32, u8)> {
            self.repeated(until)
                .into_iter()
                .map(|(sample, note)| (sample, note.place, note.length, note.velocity))
                .collect()
        }

        /// The notes of the repeat steps by `until`, each with the sample it sounds at.
        fn repeated(&mut self, until: u64) -> Vec<(u64, Note)> {
            let mut repeated = Vec::new();
            while let Some(sample) = self.sequencer.next_repeat().filter(|&next| next <= until) {
                for event in self.events(sample) {
                    if let Event::Repeated { note, .. } = event {
                        repeated.push((sample, note));
                    }
                }
            }
            self.events(until);
            repeated
        }

        /// The pitches of the repeat steps by `until`, each with the sample it sounds at.
        fn pitches(&mut self, until: u64) -> Vec<(u64, u8)> {
            self.repeated(until)
                .into_iter()
                .map(|(sample, note)| (sample, note.pitch))
                .collect()
        }

        /// The pitches started in each of the first `passes` passes of a pattern of 1 bar of 4/4,
        /// a pass every 96,000 samples from sample 0.
        fn played(&mut self, passes: u32) -> Vec<Vec<u8>> {
            (1..=u64::from(passes))
                .map(|pass| {
                    self.starts(pass * 96_000 - 1)
                        .into_iter()
                        .map(|(_, _, pitch, _)| pitch)
                        .collect()
                })
                .collect()
        }
    }

    /// 1/16 at 75%: each second step is heard a half step late.
    const SWUNG: Swing = Swing {
        grid: 480,
        percent: 75,
    };

    /// A grid of `grid` ticks at 50%, which plays straight.
    fn unswung(grid: u32) -> Swing {
        Swing { grid, percent: 50 }
    }

    /// A note at bar 0, place `k × 480`, length 480, of sound 1 at pitch 60.
    fn step(k: u16) -> Note {
        Note {
            bar: 0,
            place: k * 480,
            length: 480,
            sound: SoundNumber(1),
            pitch: 60,
            velocity: 127,
            curve: None,
            extras: Extras::NEW,
        }
    }

    #[test]
    fn ticks_become_samples_rounded_down() {
        let run = Run {
            anchor: 1_000,
            tick: 0,
            tempo: 12_000,
        };

        assert_eq!(
            [run.sample(0), run.sample(1), run.sample(2), run.sample(480)],
            [1_000, 1_012, 1_025, 7_000]
        );
        assert_eq!(run.first_tick_after(999), 0);
        assert_eq!(run.first_tick_after(1_000), 1);
        assert_eq!(run.first_tick_after(1_012), 2);
        assert_eq!(run.first_tick_after(6_999), 480);
    }

    #[test]
    fn a_bar_of_4_4_is_7_680_ticks_and_7_8_is_6_720() {
        let seven_eight = Signature { beats: 7, unit: 8 };

        assert_eq!([FOUR_FOUR.bar_ticks(), FOUR_FOUR.sixteenths()], [7_680, 16]);
        assert_eq!(
            [seven_eight.bar_ticks(), seven_eight.sixteenths()],
            [6_720, 14]
        );
    }

    #[test]
    fn notes_start_at_their_sample_and_end_after_their_length() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(4)]);

        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
        assert_eq!(rig.heard(5_999), []);
        assert_eq!(rig.heard(6_000), [Heard::End(6_000)]);
        assert_eq!(rig.heard(23_999), []);
        assert_eq!(rig.heard(24_000), [Heard::Start(0, 1_920)]);
    }

    #[test]
    fn the_pattern_loops_with_no_gap() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0)]);

        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
        assert_eq!(rig.heard(95_999), [Heard::End(6_000)]);
        assert_eq!(rig.heard(96_000), [Heard::Start(0, 0)]);
        assert_eq!(rig.heard(191_999), [Heard::End(102_000)]);
        assert_eq!(rig.heard(192_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn at_one_sample_ends_go_before_starts() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1)]);
        rig.switch(1, [step(1)]);

        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
        // Then tracks in order.
        assert_eq!(
            rig.heard(6_000),
            [
                Heard::End(6_000),
                Heard::Start(0, 480),
                Heard::Start(1, 480)
            ]
        );
    }

    #[test]
    fn a_note_over_the_loop_point_keeps_its_end() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(
            &ram,
            [Note {
                length: 960,
                ..step(15)
            }],
        );

        assert_eq!(rig.heard(89_999), []);
        assert_eq!(rig.heard(90_000), [Heard::Start(0, 7_200)]);
        assert_eq!(rig.heard(101_999), []);
        assert_eq!(rig.heard(102_000), [Heard::End(102_000)]);
        assert_eq!(rig.heard(185_999), []);
        assert_eq!(rig.heard(186_000), [Heard::Start(0, 7_200)]);
    }

    #[test]
    fn a_late_play_starts_the_notes_it_missed_in_its_first_chunk() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1)]);

        assert_eq!(
            rig.heard(7_000),
            [Heard::Start(0, 0), Heard::End(6_000), Heard::Start(0, 480)]
        );
        assert_eq!(rig.heard(11_999), []);
        assert_eq!(rig.heard(12_000), [Heard::End(12_000)]);
    }

    #[test]
    fn a_switch_starts_no_note_twice() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(8)]);
        rig.heard(10_000);

        rig.switch(0, [step(0), step(4), step(8)]);

        assert_eq!(rig.heard(23_999), []);
        assert_eq!(
            rig.heard(48_000),
            [
                Heard::Start(0, 1_920),
                Heard::End(30_000),
                Heard::Start(0, 3_840)
            ]
        );
    }

    #[test]
    fn an_advance_to_an_earlier_sample_leaves_a_switch_starting_nothing_twice() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1)]);
        rig.heard(7_000);
        // An input stamped before the step before's end.
        assert_eq!(rig.heard(3_000), []);

        rig.switch(0, [step(0), step(1), step(2)]);

        assert_eq!(
            rig.heard(12_000),
            [Heard::End(12_000), Heard::Start(0, 960)]
        );
    }

    #[test]
    fn a_jump_starts_from_its_run() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(4)]);
        rig.heard(10_000);
        let jump = Run {
            anchor: 30_000,
            tick: 1_920,
            tempo: 12_000,
        };

        rig.sequencer.play(jump, false, 1, &rig.notes);

        assert_eq!(rig.heard(29_999), []);
        assert_eq!(rig.heard(30_000), [Heard::Start(0, 1_920)]);
    }

    #[test]
    fn stop_ends_every_sounding_note() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(
            &ram,
            [
                step(0),
                Note {
                    pitch: 64,
                    ..step(0)
                },
            ],
        );
        rig.heard(0);
        let mut ended = Vec::new();

        rig.sequencer.stop(|event| ended.push(event));

        let pitches: Vec<u8> = ended
            .iter()
            .map(|event| match event {
                Event::End(sounding) => sounding.pitch,
                Event::Start { .. }
                | Event::Hit { .. }
                | Event::Beat { .. }
                | Event::Repeated { .. } => {
                    panic!("stop started {event:?}")
                }
            })
            .collect();
        assert_eq!(pitches, [60, 64]);
        assert_eq!(rig.sequencer.sounding().count(), 0);
        assert_eq!(rig.sequencer.run(), None);
        assert_eq!(rig.heard(200_000), []);
    }

    #[test]
    fn notes_past_their_bar_or_the_pattern_are_skipped() {
        let ram = NoteRam::boxed();
        let outside = [
            Note {
                place: 7_680,
                ..step(0)
            },
            Note { bar: 1, ..step(0) },
        ];
        let mut rig = Rig::new(&ram, [step(0)].into_iter().chain(outside));
        // A tree with no note inside the pattern.
        rig.switch(1, outside);

        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
        assert_eq!(
            rig.heard(191_999),
            [Heard::End(6_000), Heard::Start(0, 0), Heard::End(102_000)]
        );
    }

    #[test]
    fn a_full_table_ends_the_note_that_ends_soonest() {
        let ram = NoteRam::boxed();
        let sound_1 = (0..=127).map(|pitch| Note {
            length: 1_000 + u32::from(pitch),
            pitch,
            ..step(0)
        });
        let last = Note {
            length: 1_128,
            sound: SoundNumber(2),
            pitch: 0,
            ..step(0)
        };
        let mut rig = Rig::new(&ram, sound_1.chain([last]));

        // After the bar's first beat.
        let events = &rig.events(0)[1..];

        assert_eq!(events.len(), 130);
        assert!(
            matches!(
                events[128],
                Event::End(Sounding {
                    end: 12_500,
                    sound: SoundNumber(1),
                    pitch: 0,
                    ..
                })
            ),
            "{:?}",
            events[128]
        );
        assert!(
            matches!(events[129], Event::Start { note, .. } if note == last),
            "{:?}",
            events[129]
        );
        assert_eq!(rig.sequencer.sounding().count(), SOUNDING);
    }

    #[test]
    fn sequencer_ids_have_the_top_bit_set() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1)]);

        assert_eq!(
            rig.events(6_000),
            [
                Event::Beat {
                    first: true,
                    count_in: false
                },
                Event::Start {
                    id: NoteId(0x8000_0000),
                    track: 0,
                    note: step(0)
                },
                Event::End(Sounding {
                    id: NoteId(0x8000_0000),
                    end: 6_000,
                    track: 0,
                    sound: SoundNumber(1),
                    pitch: 60
                }),
                Event::Start {
                    id: NoteId(0x8000_0001),
                    track: 0,
                    note: step(1)
                },
            ]
        );
    }

    #[test]
    fn at_gives_the_bar_and_place_of_the_music() {
        let ram = NoteRam::boxed();
        assert_eq!(Sequencer::new().at(6_000), None);
        let mut rig = Rig::new(&ram, []);

        assert_eq!(rig.sequencer.at(6_000), Some((0, 480)));
        assert_eq!(rig.sequencer.at(96_011), Some((0, 0)));
        assert_eq!(rig.sequencer.at(96_012), Some((0, 1)));
        rig.sequencer.stop(|_| {});
        assert_eq!(rig.sequencer.at(6_000), None);
    }

    #[test]
    fn beats_come_every_quarter_in_4_4_and_every_eighth_in_7_8() {
        let (first, other) = (
            Event::Beat {
                first: true,
                count_in: false,
            },
            Event::Beat {
                first: false,
                count_in: false,
            },
        );
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);

        assert_eq!(rig.events(0), [first]);
        assert_eq!(rig.events(23_999), []);
        assert_eq!(rig.events(24_000), [other]);
        assert_eq!(rig.events(72_000), [other, other]);
        assert_eq!(rig.events(95_999), []);
        assert_eq!(rig.events(96_000), [first]);

        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            Meter {
                signature: Signature { beats: 7, unit: 8 },
                ..FOUR_BARS
            },
            [],
        );

        assert_eq!(rig.events(0), [first]);
        assert_eq!(rig.events(11_999), []);
        assert_eq!(rig.events(12_000), [other]);
        assert_eq!(rig.events(83_999), [other; 5]);
        assert_eq!(rig.events(84_000), [first]);
    }

    #[test]
    fn beats_go_in_sample_order_after_ends_and_before_starts() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            FOUR_BARS,
            [
                step(3),
                Note {
                    length: 4_800,
                    ..step(4)
                },
            ],
        );
        rig.heard(23_999);

        let events = rig.events(24_000);
        assert!(
            matches!(
                events[..],
                [
                    Event::End(_),
                    Event::Beat {
                        first: false,
                        count_in: false
                    },
                    Event::Start { .. }
                ]
            ),
            "{events:?}"
        );
        let events = rig.events(84_000);
        assert!(
            matches!(
                events[..],
                [Event::Beat { .. }, Event::Beat { .. }, Event::End(_)]
            ),
            "{events:?}"
        );
    }

    #[test]
    fn retimed_goes_on_from_the_first_tick_after() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);

        assert_eq!(
            rig.sequencer.retimed(3_000, 6_000),
            Run {
                anchor: 3_012,
                tick: 241,
                tempo: 6_000
            }
        );
        // Counting a waiting run.
        rig.sequencer.retime(Run {
            anchor: 3_012,
            tick: 241,
            tempo: 6_000,
        });
        assert_eq!(
            rig.sequencer.retimed(28_012, 12_000),
            Run {
                anchor: 28_037,
                tick: 1_242,
                tempo: 12_000
            }
        );
    }

    #[test]
    fn a_tempo_change_keeps_sounding_ends_and_moves_the_rest() {
        let ram = NoteRam::boxed();
        let long = |k| Note {
            length: 960,
            ..step(k)
        };
        let mut rig = Rig::with(&ram, FOUR_BARS, [long(0), long(4)]);
        assert_eq!(rig.heard(3_000), [Heard::Start(0, 0)]);

        let run = rig.sequencer.retimed(3_000, 6_000);
        rig.sequencer.retime(run);

        assert_eq!(rig.heard(44_986), [Heard::End(12_000)]);
        assert_eq!(rig.heard(44_987), [Heard::Start(0, 1_920)]);
    }

    #[test]
    fn a_note_starting_before_a_waiting_run_keeps_its_end() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(1)]);
        rig.heard(5_984);

        // As the audio part does: the run arrives at a chunk start before the note starts.
        rig.sequencer.retime(rig.sequencer.retimed(6_005, 6_000));

        assert_eq!(rig.heard(6_016), [Heard::Start(0, 480)]);
        assert_eq!(rig.heard(17_986), [Heard::End(12_000)]);
    }

    #[test]
    fn a_late_tempo_change_starts_nothing_twice() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(0), step(4), step(8)]);
        rig.heard(30_000);

        rig.sequencer.retime(Run {
            anchor: 3_012,
            tick: 241,
            tempo: 6_000,
        });

        assert_eq!(rig.heard(92_986), []);
        assert_eq!(rig.heard(92_987), [Heard::Start(0, 3_840)]);
    }

    #[test]
    fn a_swung_note_starts_late_and_ends_where_the_next_starts() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1), step(2)]).swung();

        assert_eq!(rig.heard(8_999), [Heard::Start(0, 0)]);
        // Tick 720.
        assert_eq!(rig.heard(9_000), [Heard::End(9_000), Heard::Start(0, 480)]);
        assert_eq!(
            rig.heard(12_000),
            [Heard::End(12_000), Heard::Start(0, 960)]
        );
    }

    #[test]
    fn a_swung_note_over_the_loop_point_ends_at_its_swung_end() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(
            &ram,
            [Note {
                length: 960,
                ..step(15)
            }],
        )
        .swung();

        // Tick 7,440.
        assert_eq!(rig.heard(92_999), []);
        assert_eq!(rig.heard(93_000), [Heard::Start(0, 7_200)]);
        // Tick 7,680 + 720.
        assert_eq!(rig.heard(104_999), []);
        assert_eq!(rig.heard(105_000), [Heard::End(105_000)]);
    }

    #[test]
    fn a_swung_note_ends_at_least_a_tick_after_its_start() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(
            &ram,
            [Note {
                place: 720,
                length: 1,
                ..step(0)
            }],
        )
        .swung();

        // Tick 840, where its end at place 721 is heard too.
        assert_eq!(rig.heard(10_500), [Heard::Start(0, 720)]);
        assert_eq!(rig.heard(10_511), []);
        assert_eq!(rig.heard(10_512), [Heard::End(10_512)]);
    }

    #[test]
    fn a_tree_sent_while_a_swung_note_waits_still_starts_it() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1)]).swung();
        // Past step 2's straight tick, before its swung one.
        rig.heard(7_000);

        rig.switch(0, [step(0), step(1), step(3)]);

        assert_eq!(rig.heard(9_000), [Heard::End(9_000), Heard::Start(0, 480)]);
    }

    #[test]
    fn a_swing_turned_down_starts_the_waiting_note_at_once() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1)]).swung();
        rig.heard(7_000);
        rig.sequencer.retime(rig.sequencer.retimed(7_000, 15_000));

        rig.sequencer.set_swing(
            0,
            Swing {
                percent: 50,
                ..SWUNG
            },
        );

        assert!(rig.heard(7_100).contains(&Heard::Start(0, 480)));
        // It started at tick 561, so its end at tick 960 goes by the new tempo.
        assert_eq!(rig.heard(11_002), [Heard::End(9_000), Heard::End(11_002)]);
    }

    #[test]
    fn a_swing_turned_up_starts_no_note_twice() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(1)]);
        rig.heard(6_500);

        rig.sequencer.set_swing(0, SWUNG);

        assert!(!rig.heard(12_000).contains(&Heard::Start(0, 480)));
    }

    #[test]
    fn a_swing_turned_up_then_a_tree_sent_starts_no_note_twice() {
        // Or a meter whose tick has passed, which seeks as a tree sent does.
        for meter in [false, true] {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(&ram, [step(0), step(1)]);
            rig.heard(6_500);
            rig.sequencer.set_swing(0, SWUNG);

            // Step 2 started at tick 480 and is now heard at 720, after tick 521.
            rig.seek_again(meter);

            assert!(
                !rig.heard(12_000).contains(&Heard::Start(0, 480)),
                "{meter}"
            );
        }
    }

    #[test]
    fn a_swing_turned_down_then_a_tree_sent_still_starts_the_waiting_note() {
        for meter in [false, true] {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(&ram, [step(0), step(1)]).swung();
            rig.heard(7_000);
            rig.sequencer.set_swing(
                0,
                Swing {
                    percent: 50,
                    ..SWUNG
                },
            );

            // Step 2 waits and is now heard at tick 480, before tick 561.
            rig.seek_again(meter);

            assert!(rig.heard(7_100).contains(&Heard::Start(0, 480)), "{meter}");
        }
    }

    #[test]
    fn a_meter_takes_over_at_its_bar_line() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            FOUR_BARS,
            [
                step(12),
                Note { bar: 1, ..step(0) },
                Note { bar: 1, ..step(12) },
                Note { bar: 2, ..step(0) },
            ],
        );
        rig.heard(50_000);

        rig.sequencer.meter(THREE_FOUR, &rig.notes);

        assert_eq!(rig.heard(71_999), []);
        assert_eq!(rig.heard(72_000), [Heard::Start(0, 5_760)]);
        assert_eq!(rig.heard(95_999), [Heard::End(78_000)]);
        assert_eq!(rig.heard(96_000), [Heard::Start(0, 0)]);
        // Bar 1's note at place 5,760 never starts.
        assert_eq!(rig.heard(167_999), [Heard::End(102_000)]);
        assert_eq!(rig.heard(168_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn a_meter_takes_over_after_what_comes_before_its_tick_in_one_advance() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(12), Note { bar: 1, ..step(0) }]);
        rig.sequencer.meter(THREE_FOUR, &rig.notes);

        let events = rig.events(96_000);

        assert!(
            matches!(
                events[..],
                [
                    ..,
                    Event::Start {
                        note: Note { place: 5_760, .. },
                        ..
                    },
                    Event::End(_),
                    Event::Beat {
                        first: true,
                        count_in: false
                    },
                    Event::Start {
                        note: Note { bar: 1, .. },
                        ..
                    }
                ]
            ),
            "{events:?}"
        );
        let (first, other) = (
            Event::Beat {
                first: true,
                count_in: false,
            },
            Event::Beat {
                first: false,
                count_in: false,
            },
        );
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);
        rig.sequencer.meter(THREE_FOUR, &rig.notes);

        assert_eq!(rig.events(96_000), [first, other, other, other, first]);
    }

    #[test]
    fn a_shorter_length_wraps_to_bar_1_at_the_bar_line() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
        // In bar index 2.
        rig.heard(200_000);

        rig.sequencer.meter(
            Meter {
                tick: 23_040,
                bar: 0,
                bars: 2,
                signature: FOUR_FOUR,
            },
            &rig.notes,
        );

        assert_eq!(rig.heard(287_999), []);
        assert_eq!(rig.heard(288_000), [Heard::Start(0, 0)]);
        assert_eq!(rig.heard(479_999), [Heard::End(294_000)]);
        assert_eq!(rig.heard(480_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn a_later_meter_replaces_a_waiting_one() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [Note { bar: 2, ..step(0) }]);

        rig.sequencer.meter(THREE_FOUR, &rig.notes);
        rig.sequencer.meter(
            Meter {
                signature: Signature { beats: 7, unit: 8 },
                ..THREE_FOUR
            },
            &rig.notes,
        );

        assert_eq!(rig.heard(179_999), []);
        assert_eq!(rig.heard(96_000 + 84_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn a_meter_coming_while_another_waits_for_an_earlier_bar_line_plays_as_the_player_has_it() {
        // The player advances to each input's sample before its meter, so it has taken the first
        // meter at its bar line; the audio part is still at the chunk start before (S19).
        let heard = |behind: u64| {
            let ram = NoteRam::boxed();
            let mut rig = Rig::with(&ram, FOUR_BARS, (0..4).map(|bar| Note { bar, ..step(0) }));
            let mut events = rig.events(200_000 - behind);
            rig.sequencer.meter(
                Meter {
                    tick: 23_040,
                    bar: 0,
                    bars: 2,
                    signature: FOUR_FOUR,
                },
                &rig.notes,
            );
            events.extend(rig.events(288_000 - behind));
            rig.sequencer.meter(
                Meter {
                    tick: 30_720,
                    bar: 1,
                    bars: 2,
                    signature: THREE_FOUR.signature,
                },
                &rig.notes,
            );
            events.extend(rig.events(600_000));
            events
        };

        assert_eq!(heard(32), heard(0));
    }

    #[test]
    fn a_late_meter_takes_over_where_the_music_is() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            FOUR_BARS,
            [
                Note { bar: 1, ..step(0) },
                Note { bar: 1, ..step(4) },
                Note { bar: 2, ..step(0) },
            ],
        );
        assert_eq!(rig.heard(100_000), [Heard::Start(0, 0)]);

        rig.sequencer.meter(THREE_FOUR, &rig.notes);

        assert_eq!(rig.heard(119_999), [Heard::End(102_000)]);
        assert_eq!(rig.heard(120_000), [Heard::Start(0, 1_920)]);
        // Bar 2 follows bar 1's 3/4.
        assert_eq!(rig.heard(167_999), [Heard::End(126_000)]);
        assert_eq!(rig.heard(168_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn while_stopped_a_meter_applies_at_once() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [Note { bar: 1, ..step(0) }]);
        rig.sequencer.stop(|_| {});

        rig.sequencer.meter(THREE_FOUR, &rig.notes);
        rig.sequencer.play(RUN, false, 1, &rig.notes);

        assert_eq!(rig.heard(71_999), []);
        assert_eq!(rig.heard(72_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn play_takes_a_waiting_meter_at_once() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [Note { bar: 1, ..step(0) }]);
        rig.sequencer.meter(THREE_FOUR, &rig.notes);

        rig.sequencer.play(
            Run {
                anchor: 50_000,
                tick: 0,
                tempo: 12_000,
            },
            false,
            1,
            &rig.notes,
        );

        assert_eq!(rig.heard(121_999), []);
        assert_eq!(rig.heard(122_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn play_takes_the_latest_waiting_meter_and_leaves_none_waiting() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [Note { bar: 1, ..step(0) }]);
        rig.sequencer.meter(THREE_FOUR, &rig.notes);
        rig.sequencer.meter(
            Meter {
                tick: 19_200,
                bar: 3,
                signature: Signature { beats: 7, unit: 8 },
                ..THREE_FOUR
            },
            &rig.notes,
        );

        rig.sequencer.play(RUN, false, 1, &rig.notes);

        assert_eq!(rig.heard(83_999), []);
        assert_eq!(rig.heard(84_000), [Heard::Start(0, 0)]);
        assert_eq!(rig.heard(419_999), [Heard::End(90_000)]);
        assert_eq!(rig.heard(420_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn stop_takes_a_waiting_meter_at_once() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);
        rig.sequencer.meter(THREE_FOUR, &rig.notes);

        rig.sequencer.stop(|_| {});
        // A switch while stopped seeks with the meter taken.
        rig.switch(0, [Note { bar: 1, ..step(0) }]);
        rig.sequencer.play(RUN, false, 1, &rig.notes);

        assert_eq!(rig.heard(71_999), []);
        assert_eq!(rig.heard(72_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn notes_past_the_bar_or_the_length_of_the_meter_are_skipped() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            Meter {
                bars: 2,
                signature: THREE_FOUR.signature,
                ..FOUR_BARS
            },
            [step(0), step(12), Note { bar: 2, ..step(4) }],
        );

        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
        // Place 5,760 never starts.
        assert_eq!(rig.heard(143_999), [Heard::End(6_000)]);
        assert_eq!(rig.heard(144_000), [Heard::Start(0, 0)]);
        // Nor does bar 2.
        assert_eq!(rig.heard(287_999), [Heard::End(150_000)]);
    }

    #[test]
    fn next_bar_line_and_at_count_a_waiting_change() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);

        assert_eq!(rig.sequencer.next_bar_line(51_024), (7_680, 1));
        assert_eq!(rig.sequencer.next_bar_line(96_524), (15_360, 2));
        rig.sequencer.meter(THREE_FOUR, &rig.notes);
        assert_eq!(rig.sequencer.next_bar_line(96_524), (7_680, 1));
        assert_eq!(rig.sequencer.at(100_000), Some((1, 320)));
        // In bar 2 of the waiting 3/4, still bar 1 of the 4/4.
        assert_eq!(rig.sequencer.at(170_000), Some((2, 160)));
        // A meter queued behind it, from the 3/4's fourth bar line on.
        rig.sequencer.meter(
            Meter {
                tick: 30_720,
                bar: 1,
                bars: 4,
                signature: FOUR_FOUR,
            },
            &rig.notes,
        );
        assert_eq!(rig.sequencer.next_bar_line(96_524), (30_720, 1));
        assert_eq!(rig.sequencer.at(170_000), Some((2, 160)));
        assert_eq!(rig.sequencer.at(459_000), Some((1, 6_000)));
        // A waiting run.
        rig.sequencer.retime(Run {
            anchor: 3_012,
            tick: 241,
            tempo: 6_000,
        });
        assert_eq!(rig.sequencer.at(28_012), Some((0, 1_241)));
    }

    #[test]
    fn a_muted_track_starts_none_of_its_notes_and_catches_none_up() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0), step(2)]);
        rig.switch(1, [step(0)]);
        rig.sequencer.mute(0, true);
        rig.sequencer.play(RUN, false, 1, &rig.notes);

        // Track 1's notes, at samples 0 and 12,000, pass unheard; track 2's note sounds.
        assert_eq!(rig.heard(0), [Heard::Start(1, 0)]);
        assert_eq!(rig.heard(12_000), [Heard::End(6_000)]);
        // Unmuted after both, nothing comes up until the next pass, whose notes take the next
        // numbers: the muted ones took none.
        rig.sequencer.mute(0, false);
        assert_eq!(rig.heard(95_999), []);
        let started: Vec<NoteId> = rig
            .events(96_000)
            .into_iter()
            .filter_map(|event| match event {
                Event::Start { id, .. } => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(started, [NoteId(0x8000_0001), NoteId(0x8000_0002)]);
    }

    #[test]
    fn a_note_sounding_at_the_mute_keeps_its_end() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0)]);
        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
        assert_eq!(rig.heard(3_000), []);

        rig.sequencer.mute(0, true);

        assert_eq!(rig.heard(6_000), [Heard::End(6_000)]);
    }

    #[test]
    fn a_count_in_clicks_one_bar_before_the_pattern_starts() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0)]).counting_in(0);
        let beat = |first| Event::Beat {
            first,
            count_in: true,
        };

        assert_eq!(rig.events(0), [beat(true)]);
        for sample in [24_000, 48_000, 72_000] {
            assert_eq!(rig.events(sample - 1), []);
            assert_eq!(rig.events(sample), [beat(false)]);
        }
        assert_eq!(rig.events(95_999), []);
        let events = rig.events(96_000);
        assert!(
            matches!(
                events[..],
                [
                    Event::Beat {
                        first: true,
                        count_in: false
                    },
                    Event::Start { note, .. }
                ] if note == step(0)
            ),
            "{events:?}"
        );
    }

    #[test]
    fn no_note_starts_during_the_count_in() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, (0..16).map(step)).counting_in(0);

        assert_eq!(rig.heard(95_999), []);
        assert_eq!(rig.heard(96_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn a_track_switched_during_the_count_in_starts_at_the_pattern_start() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []).counting_in(0);
        rig.heard(30_000);

        rig.switch(0, [step(0)]);

        assert_eq!(rig.heard(95_999), []);
        assert_eq!(rig.heard(96_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn the_music_stands_at_the_start_during_the_count_in() {
        let ram = NoteRam::boxed();
        let rig = Rig::new(&ram, []).counting_in(0);

        assert_eq!(rig.sequencer.at(50_000), Some((0, 0)));
        assert!(rig.sequencer.counting_in(95_999));
        assert!(!rig.sequencer.counting_in(96_000));
        assert!(!Sequencer::new().counting_in(0));
        let ram = NoteRam::boxed();
        let rig = Rig::with(&ram, FOUR_BARS, []).counting_in(2 * 7_680);
        assert_eq!(rig.sequencer.at(50_000), Some((2, 0)));
    }

    #[test]
    fn a_tempo_turn_during_the_count_in_moves_the_first_beat() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0)]).counting_in(0);
        rig.events(48_000);

        let run = rig.sequencer.retimed(48_000, 6_000);
        rig.sequencer.retime(run);

        assert_eq!(
            run,
            Run {
                anchor: 48_012,
                tick: 3_841,
                tempo: 6_000
            }
        );
        // The count-in's last beat, at tick 5,760.
        assert_eq!(
            rig.events(143_986),
            [Event::Beat {
                first: false,
                count_in: true
            }]
        );
        let events = rig.events(143_987);
        assert!(
            matches!(
                events[..],
                [
                    Event::Beat {
                        first: true,
                        count_in: false
                    },
                    Event::Start { .. }
                ]
            ),
            "{events:?}"
        );
    }

    #[test]
    fn a_change_during_the_count_in_takes_hold_at_the_start() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []).counting_in(0);

        assert_eq!(rig.sequencer.next_bar_line(10_000), (7_680, 0));
        // A 7/8 waiting there leaves the count-in's beats quarters.
        rig.sequencer.meter(
            Meter {
                tick: 7_680,
                bar: 0,
                bars: 1,
                signature: Signature { beats: 7, unit: 8 },
            },
            &rig.notes,
        );
        assert_eq!(rig.events(95_999).len(), 4);
        assert_eq!(
            rig.events(108_000),
            [
                Event::Beat {
                    first: true,
                    count_in: false
                },
                Event::Beat {
                    first: false,
                    count_in: false
                }
            ]
        );
        let ram = NoteRam::boxed();
        let rig = Rig::with(&ram, FOUR_BARS, []).counting_in(2 * 7_680);
        assert_eq!(rig.sequencer.next_bar_line(10_000), (3 * 7_680, 2));
    }

    #[test]
    fn next_bar_line_names_the_bar_that_starts_there() {
        let ram = NoteRam::boxed();
        let rig = Rig::with(&ram, FOUR_BARS, []);

        // Playing bar 2.
        assert_eq!(rig.sequencer.next_bar_line(100_000), (2 * 7_680, 2));
        // In the last bar, wrapped by the caller.
        assert_eq!(rig.sequencer.next_bar_line(300_000), (4 * 7_680, 4));
    }

    #[test]
    fn ticks_and_samples_of_the_run() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);

        assert_eq!(
            [rig.sequencer.tick_at(5_900), rig.sequencer.tick_at(6_000)],
            [472, 480]
        );
        assert_eq!(rig.sequencer.sample_at(480), 6_000);
        rig.sequencer.retime(Run {
            anchor: 3_012,
            tick: 241,
            tempo: 6_000,
        });
        for until in [0, 30_000] {
            // Waiting, then taken over.
            rig.events(until);
            assert_eq!(rig.sequencer.tick_at(28_012), 1_241);
            assert_eq!(rig.sequencer.sample_at(1_241), 28_012);
        }
        rig.sequencer.play(
            Run {
                anchor: 10_000,
                tick: 7_680,
                tempo: 12_000,
            },
            false,
            1,
            &rig.notes,
        );
        assert_eq!(rig.sequencer.tick_at(9_000), 7_680);
    }

    #[test]
    fn snap_goes_to_the_nearest_grid_position_of_its_bar() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);

        assert_eq!(
            [239, 240, 7_600].map(|tick| rig.sequencer.snap(tick, unswung(480))),
            [0, 480, 7_680]
        );
        assert_eq!(
            [959, 960].map(|tick| rig.sequencer.snap(tick, unswung(1_920))),
            [0, 1_920]
        );
        assert_eq!(
            [319, 320, 7_400].map(|tick| rig.sequencer.snap(tick, unswung(640))),
            [0, 640, 7_680]
        );
        rig.sequencer.meter(
            Meter {
                signature: Signature { beats: 7, unit: 8 },
                ..THREE_FOUR
            },
            &rig.notes,
        );
        rig.events(100_000);
        assert_eq!(rig.sequencer.snap(7_680 + 250, unswung(480)), 7_680 + 480);
        // The bar has 6,720 ticks, so 1/4 stops at its end.
        assert_eq!(
            [6_239, 6_240].map(|tick| rig.sequencer.snap(7_680 + tick, unswung(1_920))),
            [7_680 + 5_760, 7_680 + 6_720]
        );
        // From bar 3: the start line at tick 23,040.
        let ram = NoteRam::boxed();
        let rig = Rig::with(&ram, FOUR_BARS, []).counting_in(2 * 7_680);
        assert_eq!(
            [23_040 - 240, 23_040 - 241, 15_360].map(|tick| rig.sequencer.snap(tick, unswung(480))),
            [23_040, 22_560, 15_360]
        );
    }

    #[test]
    fn snap_goes_to_the_nearest_grid_position_as_heard() {
        let ram = NoteRam::boxed();
        let rig = Rig::new(&ram, []);

        // Step 2 is heard at 720, so 360 is half-way to it from 0; step 16 is heard at 7,440.
        assert_eq!(
            [300, 830, 360, 7_600].map(|tick| rig.sequencer.snap(tick, SWUNG)),
            [0, 720, 720, 7_680]
        );
    }

    #[test]
    fn straight_tick_undoes_swung_tick() {
        let ram = NoteRam::boxed();
        let rig = Rig::with(&ram, FOUR_BARS, []);

        assert_eq!(rig.sequencer.swung_tick(8_160, SWUNG), 8_400);
        assert_eq!(rig.sequencer.straight_tick(8_401, SWUNG), 8_162);
    }

    #[test]
    fn place_counts_on_across_passes() {
        let ram = NoteRam::boxed();
        let rig = Rig::new(&ram, []);

        assert_eq!(rig.sequencer.place(7_680), Some((0, 0)));
        assert_eq!(rig.sequencer.place(8_160), Some((0, 480)));
        let ram = NoteRam::boxed();
        let rig = Rig::new(&ram, []).counting_in(0);
        assert_eq!(rig.sequencer.place(100), None);
        assert_eq!(rig.sequencer.place(7_680), Some((0, 0)));
    }

    #[test]
    fn a_tick_before_a_new_meter_is_placed_by_the_one_before() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
        rig.sequencer.meter(THREE_FOUR, &rig.notes);
        rig.heard(100_000);

        assert_eq!(rig.sequencer.place(7_679), Some((0, 7_679)));
        assert_eq!(rig.sequencer.place(7_680), Some((1, 0)));
        assert_eq!(rig.sequencer.snap(7_500, unswung(480)), 7_680);
    }

    #[test]
    fn only_the_last_meter_that_ended_is_kept_and_play_forgets_it() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
        rig.sequencer.meter(THREE_FOUR, &rig.notes);
        rig.heard(100_000);
        // Bar 2 of 3/4 starts at tick 7,680 + 5,760.
        rig.sequencer.meter(
            Meter {
                tick: 13_440,
                bar: 2,
                ..FOUR_BARS
            },
            &rig.notes,
        );
        rig.heard(170_000);

        assert_eq!(rig.sequencer.place(7_679), None);
        // No whole bar of a kept meter reaches back to it.
        assert_eq!(rig.sequencer.snap(100, unswung(480)), 100);
        assert_eq!(rig.sequencer.place(13_439), Some((1, 5_759)));
        rig.sequencer
            .play(Run { tick: 7_680, ..RUN }, false, 1, &rig.notes);
        assert_eq!(rig.sequencer.place(7_679), None);
    }

    /// Track 0's waiting tree of `notes`, held.
    fn queued(rig: &mut Rig<'_>, notes: impl IntoIterator<Item = Note>) {
        let tree = notes
            .into_iter()
            .fold(Tree(None), |tree, note| rig.store.insert(tree, note).0);
        rig.store.hold(tree);
        rig.sequencer.queue_tree(0, tree);
    }

    #[test]
    fn a_waiting_pattern_takes_over_where_the_playing_one_next_starts() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            Meter {
                bars: 2,
                ..FOUR_BARS
            },
            [step(0)],
        );
        queued(&mut rig, [step(4)]);
        rig.sequencer.queue(Some(Meter {
            tick: 15_360,
            bars: 1,
            ..FOUR_BARS
        }));

        // Up to tick 25,600: pattern 1's step 1, then the new pattern's step 5 at 17,280 and
        // 24,960.
        assert_eq!(
            rig.starts(320_000),
            [(0, 1, 60, 0), (0, 1, 60, 1_920), (0, 1, 60, 1_920)]
        );
        assert_eq!(rig.sequencer.switch_tick(), None);
        assert_eq!(
            rig.sequencer.take_ended().map(|(_, switch)| switch.tick),
            Some(15_360)
        );
        assert_eq!(rig.sequencer.take_ended(), None);
        assert_eq!(rig.sequencer.place(15_359), Some((1, 7_679)));
    }

    #[test]
    fn a_switch_takes_over_before_a_meter_at_its_tick() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            Meter {
                bars: 2,
                ..FOUR_BARS
            },
            [step(0)],
        );
        queued(&mut rig, [step(4)]);
        rig.sequencer.queue(Some(Meter {
            tick: 15_360,
            bars: 1,
            ..FOUR_BARS
        }));

        rig.sequencer.meter(
            Meter {
                tick: 15_360,
                bar: 2,
                bars: 4,
                ..FOUR_BARS
            },
            &rig.notes,
        );

        assert_eq!(
            rig.starts(320_000),
            [(0, 1, 60, 0), (0, 1, 60, 1_920), (0, 1, 60, 1_920)]
        );
        assert_eq!(rig.sequencer.place(23_040), Some((0, 0)));
        assert_eq!(rig.sequencer.place(15_359), Some((1, 7_679)));
    }

    #[test]
    fn the_next_start_counts_the_waiting_meters() {
        let ram = NoteRam::boxed();
        let rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
        // Samples 100,000 (bar 2) and 400,000 (tick 32,000, past the first end).
        assert_eq!(rig.sequencer.next_start(100_000), 30_720);
        assert_eq!(rig.sequencer.next_start(400_000), 61_440);

        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
        rig.sequencer.meter(
            Meter {
                tick: 15_360,
                bars: 2,
                ..FOUR_BARS
            },
            &rig.notes,
        );
        assert_eq!(rig.sequencer.next_start(100_000), 15_360);

        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
        rig.sequencer.meter(
            Meter {
                tick: 23_040,
                bar: 3,
                bars: 8,
                ..FOUR_BARS
            },
            &rig.notes,
        );
        assert_eq!(rig.sequencer.next_start(100_000), 61_440);

        let ram = NoteRam::boxed();
        let rig = Rig::with(&ram, FOUR_BARS, [step(0)]).counting_in(0);
        assert_eq!(rig.sequencer.next_start(100), 7_680);
    }

    #[test]
    fn stop_lets_a_waiting_pattern_take_over_at_once() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            Meter {
                bars: 2,
                ..FOUR_BARS
            },
            [step(0)],
        );
        let playing = rig.sequencer.tree(0);
        queued(&mut rig, [step(4)]);
        let waiting = rig.sequencer.queued_tree(0);
        let switch = Meter {
            tick: 15_360,
            bars: 1,
            ..FOUR_BARS
        };
        rig.sequencer.queue(Some(switch));

        rig.sequencer.stop(|_| {});

        assert_eq!(rig.sequencer.tree(0), waiting);
        assert_eq!(rig.sequencer.queued_tree(0), Tree(None));
        assert_eq!(
            rig.sequencer.take_ended(),
            Some(([playing, Tree(None), Tree(None), Tree(None)], switch))
        );
        rig.sequencer.play(RUN, false, 1, &rig.notes);
        // Ticks 1,920 and 9,600.
        assert_eq!(rig.starts(120_000), [(0, 1, 60, 1_920), (0, 1, 60, 1_920)]);
    }

    #[test]
    fn play_drops_the_waiting_switch_and_keeps_its_trees() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            Meter {
                bars: 2,
                ..FOUR_BARS
            },
            [step(0)],
        );
        queued(&mut rig, [step(4)]);
        let waiting = rig.sequencer.queued_tree(0);
        rig.sequencer.queue(Some(Meter {
            tick: 15_360,
            bars: 1,
            ..FOUR_BARS
        }));

        rig.sequencer.play(RUN, false, 1, &rig.notes);

        assert_eq!(rig.sequencer.switch_tick(), None);
        assert_eq!(rig.sequencer.queued_tree(0), waiting);
        assert_eq!(rig.starts(192_000), [(0, 1, 60, 0), (0, 1, 60, 0)]);
    }

    #[test]
    fn beat_on_is_the_first_half_of_each_beat() {
        let on = |mut rig: Rig<'_>, samples: [u64; 4]| {
            samples.map(|sample| {
                rig.events(sample);
                rig.sequencer.beat_on(sample)
            })
        };
        let quarters = [0, 11_999, 12_000, 24_000];

        let ram = NoteRam::boxed();
        assert_eq!(on(Rig::new(&ram, []), quarters), [true, true, false, true]);
        let ram = NoteRam::boxed();
        assert_eq!(
            on(Rig::new(&ram, []).counting_in(0), quarters),
            [true, true, false, true]
        );
        let ram = NoteRam::boxed();
        assert_eq!(
            on(
                Rig::with(
                    &ram,
                    Meter {
                        signature: Signature { beats: 7, unit: 8 },
                        ..FOUR_BARS
                    },
                    []
                ),
                [0, 5_999, 6_000, 12_000]
            ),
            [true, true, false, true]
        );
    }

    /// Sound 1 at pitch 60 on every beat of bar 1, and `other` with it.
    fn beats(other: impl Fn(Note) -> Note) -> impl Iterator<Item = Note> {
        (0..4).flat_map(move |beat| [step(beat * 4), other(step(beat * 4))])
    }

    #[test]
    fn an_erase_starts_nothing_of_its_sound_until_it_ends() {
        let sound_2 = |note| Note {
            sound: SoundNumber(2),
            ..note
        };
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, beats(sound_2));
        rig.switch(1, beats(sound_2));
        rig.starts(23_999);

        rig.sequencer.erase(0, SoundNumber(1), None);

        assert_eq!(
            rig.starts(95_999),
            [1_920, 3_840, 5_760]
                .into_iter()
                .flat_map(|place| [(0, 2, 60, place), (1, 1, 60, place), (1, 2, 60, place)])
                .collect::<Vec<_>>()
        );
        // With a pitch, only that pitch.
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, beats(|note| Note { pitch: 64, ..note }));
        rig.sequencer
            .erase(0, SoundNumber(1), Some(Chord::note(64)));
        assert_eq!(
            rig.starts(95_999),
            [0, 1_920, 3_840, 5_760].map(|place| (0, 1, 60, place))
        );
    }

    #[test]
    fn an_erase_of_a_chord_starts_none_of_its_pitches() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(
            &ram,
            [57, 60, 62, 64].map(|pitch| Note { pitch, ..step(0) }),
        );

        rig.sequencer.erase(
            0,
            SoundNumber(1),
            Some(Chord {
                pitch: 57,
                shape: 137,
            }),
        );

        assert_eq!(rig.starts(95_999), [(0, 1, 62, 0)]);
    }

    #[test]
    fn an_ended_erase_skips_its_notes_until_its_until() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, (0..4).map(|beat| step(beat * 4)));
        rig.sequencer.erase(0, SoundNumber(1), None);
        assert_eq!(rig.heard(47_999), []);

        // Just past beat 3's sample.
        rig.sequencer
            .end_erase(Some((0, SoundNumber(1), None)), 48_001);

        assert_eq!(rig.heard(48_000), []);
        assert_eq!(rig.sequencer.erases.iter().flatten().count(), 1);
        assert_eq!(rig.heard(72_000), [Heard::Start(0, 5_760)]);
        assert!(rig.sequencer.erases.iter().all(Option::is_none));
    }

    #[test]
    fn end_erase_ends_the_first_running_entry_of_its_kind_or_all() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0)]);
        rig.sequencer.erase(0, SoundNumber(1), None);
        rig.sequencer.erase(0, SoundNumber(1), None);

        rig.sequencer.end_erase(Some((0, SoundNumber(1), None)), 0);

        // The other still runs.
        assert_eq!(rig.heard(95_999), []);
        rig.sequencer
            .erase(0, SoundNumber(1), Some(Chord::note(60)));
        rig.sequencer.end_erase(None, 0);
        assert_eq!(rig.heard(96_000), [Heard::Start(0, 0)]);
    }

    #[test]
    fn stop_drops_every_erase_and_play_keeps_them() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0)]);
        rig.sequencer.erase(0, SoundNumber(1), None);

        rig.sequencer.play(RUN, false, 1, &rig.notes);

        assert_eq!(rig.heard(0), []);
        // An ended one is kept until its `until`.
        rig.sequencer.end_erase(None, 1);
        rig.sequencer.play(RUN, false, 1, &rig.notes);
        assert_eq!(rig.heard(0), []);
        rig.sequencer.stop(|_| {});
        rig.sequencer.play(RUN, false, 1, &rig.notes);
        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
    }

    #[test]
    fn a_full_table_drops_a_new_erase() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [step(0)]);
        for sound in 2..2 + 2 * ERASES as u32 {
            rig.sequencer.erase(0, SoundNumber(sound), None);
        }

        rig.sequencer.erase(0, SoundNumber(1), None);

        assert_eq!(rig.heard(0), [Heard::Start(0, 0)]);
    }

    #[test]
    fn due_tick_is_the_first_tick_at_or_after_a_sample() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, []);

        // Ticks 1 and 2 are at samples 12 and 25.
        assert_eq!(
            [0, 1, 12, 13, 25].map(|sample| rig.sequencer.due_tick(sample)),
            [0, 1, 1, 2, 2]
        );
        rig.sequencer.play(
            Run {
                anchor: 1_000,
                tick: 7_680,
                tempo: 12_000,
            },
            false,
            1,
            &rig.notes,
        );
        assert_eq!(
            [0, 1_000, 1_001].map(|sample| rig.sequencer.due_tick(sample)),
            [7_680, 7_680, 7_681]
        );
    }

    const PAD: RepeatId = RepeatId::Pad { track: 0, pad: 0 };

    /// Starts sound 1's `Chord::note(60)` at velocity 100, held, heard at `sample`.
    fn start(sample: u64) -> RepeatChange {
        RepeatChange::Start {
            sound: SoundNumber(1),
            key: Chord::note(60),
            velocity: 100,
            kept: false,
            heard: sample,
        }
    }

    fn samples(steps: &[(u64, u16, u32, u8)]) -> Vec<u64> {
        steps.iter().map(|step| step.0).collect()
    }

    #[test]
    fn a_repeat_plays_at_once_then_on_the_grid_after_its_nearest_position() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.events(6_500);

        // Tick 520.
        rig.sequencer.repeat(6_500, PAD, start(6_500));

        assert_eq!(
            rig.steps(18_000),
            [
                (6_500, 480, 240, 100),
                (12_000, 960, 240, 100),
                (18_000, 1_440, 240, 100)
            ]
        );
    }

    #[test]
    fn a_press_just_before_a_grid_position_counts_for_it() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.events(5_900);

        // Tick 472.
        rig.sequencer.repeat(5_900, PAD, start(5_900));

        assert_eq!(
            rig.steps(12_000),
            [(5_900, 480, 240, 100), (12_000, 960, 240, 100)]
        );
    }

    #[test]
    fn repeats_take_the_tracks_swing() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []).swung();

        rig.sequencer.repeat(0, PAD, start(0));

        // Tick 720.
        assert_eq!(
            rig.steps(12_000),
            [
                (0, 0, 240, 100),
                (9_000, 480, 240, 100),
                (12_000, 960, 240, 100)
            ]
        );
    }

    #[test]
    fn a_step_ends_after_its_length_and_the_last_plays_out_after_the_end() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.events(6_500);
        rig.sequencer.repeat(6_500, PAD, start(6_500));
        rig.steps(13_000);

        rig.sequencer.repeat(13_000, PAD, RepeatChange::End);

        assert_eq!(rig.sequencer.repeating(PAD), None);
        assert_eq!(rig.heard(14_999), []);
        assert_eq!(rig.heard(15_000), [Heard::End(15_000)]);
        assert_eq!(rig.steps(30_000), []);
    }

    #[test]
    fn a_repeat_over_the_loop_point_plays_bar_1_once() {
        // Or over a switch at the bar line, whose first note starts before the step.
        for switch in [false, true] {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(&ram, [step(0)]);
            if switch {
                queued(
                    &mut rig,
                    [Note {
                        pitch: 64,
                        ..step(0)
                    }],
                );
                rig.sequencer.queue(Some(Meter {
                    tick: 7_680,
                    ..rig.sequencer.meter
                }));
            }
            rig.events(84_000);

            rig.sequencer.repeat(84_000, PAD, start(84_000));

            assert_eq!(
                rig.steps(95_999),
                [(84_000, 6_720, 240, 100), (90_000, 7_200, 240, 100)],
                "{switch}"
            );
            let events = rig.events(96_000);
            assert!(
                matches!(
                    events[..],
                    [
                        Event::Beat {
                            first: true,
                            count_in: false
                        },
                        Event::Start {
                            note: Note { pitch, .. },
                            ..
                        },
                        Event::Repeated {
                            note: Note {
                                bar: 0,
                                place: 0,
                                ..
                            },
                            tick: 7_680,
                            ..
                        }
                    ] if pitch == if switch { 64 } else { 60 }
                ),
                "{switch} {events:?}"
            );
            assert_eq!(rig.steps(101_999), [], "{switch}");
        }
    }

    #[test]
    fn a_grid_change_takes_hold_from_the_next_step() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.repeat(0, PAD, start(0));
        rig.steps(1_000);

        rig.sequencer.set_swing(0, unswung(960));

        assert_eq!(
            rig.steps(24_000),
            [(12_000, 960, 480, 100), (24_000, 1_920, 480, 100)]
        );
    }

    #[test]
    fn a_repeat_plays_no_grid_position_twice_or_once_it_passed() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.repeat(0, PAD, start(0));
        rig.steps(6_500);

        // The step at tick 480 is now heard at 720.
        rig.sequencer.set_swing(0, SWUNG);

        assert_eq!(samples(&rig.steps(12_000)), [12_000]);
        // A finer grid long after the last step goes on from the first position not passed.
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.set_swing(0, unswung(1_920));
        rig.sequencer.repeat(0, PAD, start(0));
        rig.steps(20_000);
        rig.sequencer.set_swing(0, unswung(480));
        assert_eq!(samples(&rig.steps(30_000)), [24_000, 30_000]);
    }

    #[test]
    fn stopped_repeats_count_from_the_first_step_at_the_tempo() {
        for (swing, heard) in [
            (Swing::NEW, [1_000, 7_000, 13_000, 25_000]),
            // The fourth is a pair's second again: 720 ticks after the third at 60 BPM.
            (SWUNG, [1_000, 10_000, 13_000, 31_000]),
        ] {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(&ram, []).stopped();
            rig.sequencer.set_swing(0, swing);
            rig.sequencer.set_tempo(12_000);
            rig.events(1_000);

            rig.sequencer.repeat(1_000, PAD, start(1_000));

            let mut steps = samples(&rig.steps(13_000));
            // A tempo change counts on from the last step.
            rig.sequencer.set_tempo(6_000);
            steps.extend(samples(&rig.steps(31_000)));
            assert_eq!(steps[..4], heard, "{swing:?}");
        }
    }

    #[test]
    fn play_moves_a_held_repeat_onto_the_patterns_grid_and_stop_counts_it_on() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []).stopped();
        rig.events(1_000);
        rig.sequencer.repeat(1_000, PAD, start(1_000));
        assert_eq!(samples(&rig.steps(10_000)), [1_000, 7_000]);

        rig.sequencer.play(
            Run {
                anchor: 10_000,
                ..RUN
            },
            false,
            1,
            &rig.notes,
        );

        assert_eq!(
            rig.steps(20_000),
            [(10_000, 0, 240, 100), (16_000, 480, 240, 100)]
        );
        rig.sequencer.stop(|_| {});
        assert_eq!(samples(&rig.steps(22_000)), [22_000]);
    }

    #[test]
    fn since_moves_to_the_last_step_where_the_stopped_count_starts_again() {
        let since = |rig: &Rig<'_>| rig.sequencer.repeating(PAD).map(|repeat| repeat.since);
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []).stopped();
        rig.events(1_000);
        rig.sequencer.repeat(1_000, PAD, start(1_000));
        rig.steps(7_000);
        assert_eq!(since(&rig), Some(1_000));

        rig.sequencer.set_tempo(6_000);

        assert_eq!(since(&rig), Some(7_000));
        rig.sequencer.play(
            Run {
                anchor: 10_000,
                ..RUN
            },
            false,
            1,
            &rig.notes,
        );
        // Steps at 10,000 and 16,000.
        rig.steps(20_000);
        assert_eq!(since(&rig), Some(7_000));
        rig.sequencer.stop(|_| {});
        assert_eq!(since(&rig), Some(16_000));
    }

    #[test]
    fn velocity_changes_from_the_next_step() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.events(6_500);
        rig.sequencer.repeat(6_500, PAD, start(6_500));
        rig.steps(7_000);

        rig.sequencer.repeat(7_000, PAD, RepeatChange::Velocity(40));

        assert_eq!(rig.steps(12_000), [(12_000, 960, 240, 40)]);
        assert_eq!(
            rig.sequencer.repeating(PAD),
            Some(Repeating {
                kept: false,
                velocity: 40,
                since: 6_500
            })
        );
    }

    #[test]
    fn stop_and_end_repeats_end_the_kept_and_keep_the_held() {
        let kept = RepeatId::Pad { track: 0, pad: 1 };
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.repeat(0, PAD, start(0));
        rig.sequencer.repeat(
            0,
            kept,
            RepeatChange::Start {
                sound: SoundNumber(1),
                key: Chord::note(62),
                velocity: 100,
                kept: true,
                heard: 0,
            },
        );
        rig.steps(1_000);

        rig.sequencer.stop(|_| {});

        assert_eq!(rig.sequencer.repeating(kept), None);
        assert_eq!(samples(&rig.steps(12_000)), [6_000, 12_000]);
        rig.sequencer.end_repeats(true);
        assert_eq!(rig.sequencer.repeating(PAD), None);
        assert_eq!(rig.steps(30_000), []);
    }

    #[test]
    fn forget_sound_ends_its_repeats() {
        let other = RepeatId::Pad { track: 0, pad: 1 };
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.repeat(0, PAD, start(0));
        rig.sequencer.repeat(
            0,
            other,
            RepeatChange::Start {
                sound: SoundNumber(2),
                key: Chord::note(60),
                velocity: 100,
                kept: false,
                heard: 0,
            },
        );
        rig.steps(0);

        rig.sequencer.forget_sound(SoundNumber(1));

        let sounds: Vec<u32> = rig
            .events(12_000)
            .into_iter()
            .filter_map(|event| match event {
                Event::Repeated { note, .. } => Some(note.sound.0),
                _ => None,
            })
            .collect();
        assert_eq!(sounds, [2, 2]);
        assert_eq!(rig.sequencer.repeating(PAD), None);
    }

    #[test]
    fn a_muted_track_still_repeats() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.mute(0, true);
        // And under an erase of its sound.
        rig.sequencer.erase(0, SoundNumber(1), None);

        rig.sequencer.repeat(0, PAD, start(0));

        assert_eq!(samples(&rig.steps(12_000)), [0, 6_000, 12_000]);
    }

    #[test]
    fn next_repeat_gives_the_next_steps_sample() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        assert_eq!(rig.sequencer.next_repeat(), None);
        rig.events(6_500);

        rig.sequencer.repeat(6_500, PAD, start(6_500));

        assert_eq!(rig.sequencer.next_repeat(), Some(6_500));
        rig.events(6_500);
        assert_eq!(rig.sequencer.next_repeat(), Some(12_000));
    }

    #[test]
    fn an_arpeggio_keeps_its_keys_in_the_order_pressed_and_ends_with_its_last() {
        let arp = RepeatId::Arp {
            track: 0,
            kept: false,
        };
        let key = |pitch, down| RepeatChange::Key {
            key: Chord::note(pitch),
            down,
        };
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.repeat(0, arp, start(0));

        rig.sequencer.repeat(0, arp, key(67, true));
        rig.sequencer.repeat(0, arp, key(64, true));
        rig.sequencer.repeat(0, arp, key(60, false));

        assert_eq!(
            rig.sequencer.repeat_keys(arp),
            [Chord::note(67), Chord::note(64)]
        );
        // A pad's one key, and none of a repeat that does not run.
        assert_eq!(rig.sequencer.repeat_keys(PAD), []);
        rig.sequencer.repeat(0, PAD, start(0));
        assert_eq!(rig.sequencer.repeat_keys(PAD), [Chord::note(60)]);
        rig.sequencer.repeat(0, arp, key(67, false));
        rig.sequencer.repeat(0, arp, key(64, false));
        assert_eq!(rig.sequencer.repeating(arp), None);
        assert_eq!(rig.sequencer.repeat_keys(arp), []);
    }

    const ARP: RepeatId = RepeatId::Arp {
        track: 0,
        kept: false,
    };

    fn press(pitch: u8, down: bool) -> RepeatChange {
        RepeatChange::Key {
            key: Chord::note(pitch),
            down,
        }
    }

    fn mode(mode: u8) -> RepeatSettings {
        RepeatSettings {
            mode,
            range: 1,
            length: 50,
        }
    }

    #[test]
    fn an_arpeggio_plays_its_keys_by_mode_and_takes_keys_from_the_next_step() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.set_repeat(0, mode(1));
        rig.sequencer.repeat(0, ARP, start(0));
        assert_eq!(rig.pitches(1_000), [(0, 60)]);

        rig.sequencer.repeat(1_000, ARP, press(64, true));
        assert_eq!(rig.pitches(12_000), [(6_000, 64), (12_000, 60)]);

        rig.sequencer.repeat(13_000, ARP, press(60, false));
        assert_eq!(rig.pitches(18_000), [(18_000, 64)]);

        rig.sequencer.repeat(19_000, ARP, press(64, false));
        assert_eq!(rig.pitches(40_000), []);
    }

    #[test]
    fn chord_mode_plays_each_pitch_of_a_step_as_a_note_of_its_own() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.set_repeat(0, mode(5));
        rig.sequencer.repeat(0, ARP, start(0));
        rig.sequencer.repeat(0, ARP, press(64, true));
        rig.sequencer.repeat(0, ARP, press(67, true));

        let (ids, pitches): (Vec<NoteId>, Vec<u8>) = rig
            .events(0)
            .into_iter()
            .filter_map(|event| match event {
                Event::Repeated { id, note, .. } => Some((id, note.pitch)),
                _ => None,
            })
            .unzip();

        assert_eq!(pitches, [60, 64, 67]);
        assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
        assert_eq!(rig.sequencer.sounding().count(), 3);
    }

    /// The pitches of an arpeggio of 7 keys on mode Random that starts at `first`, for 16 steps.
    fn random_arpeggio(first: u64) -> Vec<u8> {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, []);
        rig.sequencer.set_repeat(0, mode(4));
        rig.events(first);
        rig.sequencer.repeat(first, ARP, start(first));
        for pitch in 61..67 {
            rig.sequencer.repeat(first, ARP, press(pitch, true));
        }
        let pitches = rig.pitches(first + 90_000);
        pitches.into_iter().map(|(_, pitch)| pitch).collect()
    }

    #[test]
    fn a_random_arpeggio_plays_the_same_on_every_run() {
        assert_eq!(random_arpeggio(0), random_arpeggio(0));
        assert_eq!(random_arpeggio(6_000).len(), 16);
        // Two arpeggios started apart pick differently.
        assert_ne!(random_arpeggio(0), random_arpeggio(6_000));
        // Step k picks Up's item `seed(first + k) % 7`, the keys being 60 to 66.
        for first in [0, 6_000] {
            let picks: Vec<u8> = (0..16)
                .map(|step| 60 + (seed(first + step) % 7) as u8)
                .collect();
            assert_eq!(random_arpeggio(first.into()), picks, "{first}");
        }
    }

    #[test]
    fn stop_and_a_tempo_change_do_not_restart_the_arpeggios_order() {
        for settings in [mode(1), mode(4)] {
            let played = |interrupted: bool| {
                let ram = NoteRam::boxed();
                let mut rig = Rig::new(&ram, []);
                rig.sequencer.set_repeat(0, settings);
                rig.sequencer.repeat(0, ARP, start(0));
                for pitch in [64, 67, 69] {
                    rig.sequencer.repeat(0, ARP, press(pitch, true));
                }
                let mut played = rig.pitches(7_000);
                if interrupted {
                    rig.sequencer.stop(|_| {});
                    rig.sequencer.set_tempo(6_000);
                }
                played.extend(rig.pitches(120_000));
                played
                    .into_iter()
                    .map(|(_, pitch)| pitch)
                    .collect::<Vec<_>>()
            };
            let (steady, stopped) = (played(false), played(true));

            assert_eq!(stopped.len(), 11, "{settings:?}");
            assert_eq!(stopped, steady[..11], "{settings:?}");
        }
    }

    #[test]
    fn the_fastest_grid_at_the_top_tempo_steps_on_without_a_double() {
        let ram = NoteRam::boxed();
        // Track 1's 128 notes fill the table through the run.
        let mut rig = Rig::new(&ram, []);
        rig.switch(
            1,
            (0..=127).map(|pitch| Note {
                length: 7_680,
                sound: SoundNumber(2),
                pitch,
                ..step(0)
            }),
        );
        // 300 BPM: 5 samples a tick, so a step of 1/64T every 400.
        rig.sequencer.play(
            Run {
                tempo: 30_000,
                ..RUN
            },
            false,
            1,
            &rig.notes,
        );
        rig.sequencer.set_swing(0, unswung(80));
        rig.sequencer.set_repeat(
            0,
            RepeatSettings {
                mode: 0,
                range: 1,
                length: 100,
            },
        );
        let mut heard = Vec::new();

        // Each pad pressed just before a grid position, 397 samples after the one before.
        for sample in 0..20_000 {
            heard.extend(rig.events(sample).into_iter().map(|event| (sample, event)));
            if sample % 397 == 0 && sample / 397 < 12 {
                let pad = (sample / 397) as u8;
                rig.sequencer.repeat(
                    sample,
                    RepeatId::Pad { track: 0, pad },
                    RepeatChange::Start {
                        sound: SoundNumber(1),
                        key: Chord::note(60 + pad),
                        velocity: 100,
                        kept: false,
                        heard: sample,
                    },
                );
                heard.extend(rig.events(sample).into_iter().map(|event| (sample, event)));
            }
        }

        let mut last = [None; 128];
        for (at, &(sample, event)) in heard.iter().enumerate() {
            match event {
                Event::Repeated { note, .. } => {
                    let last = &mut last[usize::from(note.pitch)];
                    assert!(last.is_none_or(|last| sample > last), "{sample} {note:?}");
                    *last = Some(sample);
                }
                Event::End(sounding) if sounding.end == sample => assert!(
                    heard[..at]
                        .iter()
                        .rev()
                        .take_while(|(before, _)| *before == sample)
                        .all(|(_, event)| !matches!(event, Event::Repeated { .. })),
                    "an end after a step at {sample}"
                ),
                _ => {}
            }
        }
        // Every pad still steps in the last 400 samples, beside the 116 notes left of track 1.
        assert!(
            (60..72).all(|pitch| last[pitch].is_some_and(|last| last >= 19_600)),
            "{last:?}"
        );
        assert_eq!(rig.sequencer.sounding().count(), SOUNDING);
    }

    /// A note at bar 0, `place`, `length` ticks long, of sound 1 at pitch 60 and velocity 100, of
    /// `hits` hits at SHAPE `shape`.
    fn ratchet(place: u16, length: u32, hits: u8, shape: u8) -> Note {
        Note {
            place,
            length,
            velocity: 100,
            extras: Extras {
                hits,
                shape,
                ..Extras::NEW
            },
            ..step(0)
        }
    }

    #[test]
    fn a_ratchet_splits_its_note_into_even_hits() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, 0)]);

        assert_eq!(
            rig.hits(6_000, 500),
            [(0, 100), (1_500, 100), (3_000, 100), (4_500, 100)]
        );
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, 0)]);
        assert_eq!(
            rig.heard(6_000),
            [
                Heard::Start(0, 0),
                Heard::End(1_500),
                Heard::Hit(0),
                Heard::End(3_000),
                Heard::Hit(0),
                Heard::End(4_500),
                Heard::Hit(0),
                Heard::End(6_000)
            ]
        );
    }

    #[test]
    fn rising_and_falling_hits_step_their_velocity() {
        for (shape, velocities) in [(1, [25, 50, 75, 100]), (2, [100, 75, 50, 25])] {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, shape)]);

            assert_eq!(
                rig.hits(6_000, 500),
                [0, 1_500, 3_000, 4_500]
                    .into_iter()
                    .zip(velocities)
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn swing_moves_the_first_hit_and_the_hits_split_what_is_heard() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(480, 480, 2, 0)]).swung();

        // Ticks 720 and 960 as heard.
        assert_eq!(rig.hits(12_000, 500), [(9_000, 100), (10_500, 100)]);
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(480, 480, 2, 0)]).swung();
        assert_eq!(
            rig.heard(12_000),
            [
                Heard::Start(0, 480),
                Heard::End(10_500),
                Heard::Hit(0),
                Heard::End(12_000)
            ]
        );
    }

    #[test]
    fn every_hit_lasts_a_sample_at_the_least() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 1, 8, 0)]);

        assert_eq!(
            rig.hits(12, 1),
            [0, 1, 3, 4, 6, 7, 9, 10].map(|sample| (sample, 100))
        );
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 1, 8, 0)]);
        let ends: Vec<u64> = rig
            .heard(12)
            .into_iter()
            .filter_map(|heard| match heard {
                Heard::End(end) => Some(end),
                Heard::Start(..) | Heard::Hit(_) => None,
            })
            .collect();
        assert_eq!(ends, [1, 3, 4, 6, 7, 9, 10, 12]);
    }

    #[test]
    fn a_ratchet_over_the_loop_point_plays_each_hit_once() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(7_200, 960, 4, 0)]);

        assert_eq!(
            rig.hits(186_000, 500),
            [90_000, 93_000, 96_000, 99_000, 186_000].map(|sample| (sample, 100))
        );
    }

    #[test]
    fn a_mute_or_an_erase_drops_the_hits_to_come() {
        let silences: [fn(&mut Sequencer); 2] = [
            |sequencer| sequencer.mute(0, true),
            |sequencer| sequencer.erase(0, SoundNumber(1), None),
        ];
        for silence in silences {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, 0)]);
            assert_eq!(
                rig.heard(2_000),
                [Heard::Start(0, 0), Heard::End(1_500), Heard::Hit(0)]
            );

            silence(&mut rig.sequencer);

            assert_eq!(rig.heard(95_999), [Heard::End(3_000)]);
        }
    }

    #[test]
    fn stop_drops_the_hits_to_come() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, 0)]);
        rig.heard(2_000);
        let mut ended = Vec::new();

        rig.sequencer.stop(|event| ended.push(event));

        assert!(
            matches!(ended[..], [Event::End(Sounding { end: 3_000, .. })]),
            "{ended:?}"
        );
        assert_eq!(rig.heard(200_000), []);
    }

    #[test]
    fn a_tempo_change_a_jump_or_a_switch_leaves_the_hits_where_they_were() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, 0)]);
        rig.hits(2_000, 500);

        rig.sequencer.retime(rig.sequencer.retimed(2_000, 6_000));

        assert_eq!(rig.hits(6_000, 500), [(3_000, 100), (4_500, 100)]);
        // A jump to tick 0, whose note splits its own hits.
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, 0)]);
        rig.hits(2_000, 500);
        rig.sequencer.play(
            Run {
                anchor: 2_000,
                ..RUN
            },
            false,
            1,
            &rig.notes,
        );
        assert_eq!(
            rig.hits(8_000, 500),
            [2_000, 3_000, 3_500, 4_500, 5_000, 6_500].map(|sample| (sample, 100))
        );
        // A switch to an empty pattern at the bar line.
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(7_200, 960, 4, 0)]);
        rig.sequencer.queue(Some(Meter {
            tick: 7_680,
            bars: 1,
            ..FOUR_BARS
        }));
        assert_eq!(
            rig.hits(200_000, 500),
            [90_000, 93_000, 96_000, 99_000].map(|sample| (sample, 100))
        );
    }

    #[test]
    fn at_one_sample_a_hit_starts_after_every_end() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 480, 4, 0)]);
        rig.switch(
            1,
            [Note {
                length: 120,
                ..step(0)
            }],
        );

        // Track 0's first hit and track 1's note end at 1,500.
        assert_eq!(
            rig.heard(1_500),
            [
                Heard::Start(0, 0),
                Heard::Start(1, 0),
                Heard::End(1_500),
                Heard::End(1_500),
                Heard::Hit(0)
            ]
        );
    }

    #[test]
    fn at_one_sample_starts_go_by_track_with_each_tracks_hits_first() {
        let notes = [
            ratchet(0, 480, 2, 0),
            Note {
                place: 240,
                ..step(0)
            },
        ];
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, notes);
        rig.switch(1, notes);

        // The second hits and the notes at place 240 all start at 3,000.
        assert_eq!(
            rig.heard(3_000),
            [
                Heard::Start(0, 0),
                Heard::Start(1, 0),
                Heard::End(3_000),
                Heard::End(3_000),
                Heard::Hit(0),
                Heard::Start(0, 240),
                Heard::Hit(1),
                Heard::Start(1, 240)
            ]
        );
    }

    #[test]
    fn hits_go_in_sample_order_among_the_ends_and_the_beats() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(0, 3_840, 4, 0)]);
        rig.switch(
            1,
            [Note {
                length: 1_440,
                ..step(0)
            }],
        );

        // Hits at 12,000, 24,000 and 36,000; track 1's note ends at 18,000.
        let events = rig.events(48_000);
        assert!(
            matches!(
                events[..],
                [
                    Event::Beat { .. },
                    Event::Start { .. },
                    Event::Start { .. },
                    Event::End(Sounding { end: 12_000, .. }),
                    Event::Hit { .. },
                    Event::End(Sounding { end: 18_000, .. }),
                    Event::End(Sounding { end: 24_000, .. }),
                    Event::Beat { .. },
                    Event::Hit { .. },
                    Event::End(Sounding { end: 36_000, .. }),
                    Event::Hit { .. },
                    Event::End(Sounding { end: 48_000, .. }),
                    Event::Beat { .. }
                ]
            ),
            "{events:?}"
        );
    }

    #[test]
    fn a_ratchet_past_a_full_hits_table_plays_its_first_hit() {
        let ram = NoteRam::boxed();
        let sound_1 = (0..=127).map(|pitch| Note {
            pitch,
            ..ratchet(0, 480, 8, 0)
        });
        let last = Note {
            sound: SoundNumber(2),
            pitch: 0,
            ..ratchet(0, 480, 8, 0)
        };
        let mut rig = Rig::new(&ram, sound_1.chain([last]));
        // Beside a repeat stepping every 1,000 samples.
        rig.sequencer.set_swing(0, unswung(80));
        rig.sequencer.repeat(0, PAD, start(0));

        let events: Vec<(u64, Event)> = (0..=6_000)
            .flat_map(|sample| {
                rig.events(sample)
                    .into_iter()
                    .map(move |event| (sample, event))
            })
            .collect();

        for (at, &(sample, event)) in events.iter().enumerate() {
            if let Event::End(sounding) = event
                && sounding.end == sample
            {
                assert!(
                    events[..at]
                        .iter()
                        .rev()
                        .take_while(|(before, _)| *before == sample)
                        .all(|(_, event)| matches!(event, Event::End(_) | Event::Beat { .. })),
                    "an end after a start at {sample}"
                );
            }
        }
        // Each sound's starts and hits.
        let count = |sound| {
            events
                .iter()
                .fold([0, 0], |[starts, hits], (_, event)| match event {
                    Event::Start { note, .. } if note.sound == SoundNumber(sound) => {
                        [starts + 1, hits]
                    }
                    Event::Hit { sound: of, .. } if *of == SoundNumber(sound) => [starts, hits + 1],
                    _ => [starts, hits],
                })
        };
        assert_eq!(count(1), [128, 128 * 7]);
        assert_eq!(count(2), [1, 0]);
    }

    /// `step(0)` at `pitch` of CONDITION `condition`.
    fn conditioned(pitch: u8, condition: u8) -> Note {
        Note {
            pitch,
            extras: Extras {
                condition,
                ..Extras::NEW
            },
            ..step(0)
        }
    }

    #[test]
    fn a_b_plays_on_time_a_of_every_b() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(
            &ram,
            [(60, 0), (61, 1), (62, 4), (63, 9)].map(|(pitch, key)| conditioned(pitch, key)),
        );

        // Always, 1:2, 2:3 and 4:4.
        let played: [&[u8]; 8] = [
            &[60, 61],
            &[60, 62],
            &[60, 61],
            &[60, 63],
            &[60, 61, 62],
            &[60],
            &[60, 61],
            &[60, 62, 63],
        ];
        assert_eq!(rig.played(8), played);
    }

    #[test]
    fn a_chance_plays_about_its_share_and_the_same_every_replay() {
        let notes = [conditioned(60, 38), conditioned(61, 40)];
        let ram = NoteRam::boxed();
        let played = Rig::new(&ram, notes).played(1_000);
        let times = |pitch| played.iter().filter(|pass| pass.contains(&pitch)).count();

        // 50% and 10%.
        assert!((400..=600).contains(&times(60)), "{}", times(60));
        assert!((50..=150).contains(&times(61)), "{}", times(61));
        let ram = NoteRam::boxed();
        assert_eq!(Rig::new(&ram, notes).played(1_000), played);
    }

    #[test]
    fn each_note_of_a_chord_tosses_its_own_coin() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [60, 64, 67].map(|pitch| conditioned(pitch, 38)));

        assert!(
            rig.played(100)
                .iter()
                .any(|pass| !pass.is_empty() && pass.len() < 3)
        );
    }

    #[test]
    fn a_skipped_note_takes_no_number_and_plays_no_hit() {
        let ratcheted = ratchet(0, 480, 4, 0);
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(
            &ram,
            [Note {
                extras: Extras {
                    condition: 1,
                    ..ratcheted.extras
                },
                ..ratcheted
            }],
        );
        // The numbers of the starts and the hits by `until`, without the top bit.
        let mut numbers = |until| -> Vec<u32> {
            rig.events(until)
                .into_iter()
                .filter_map(|event| match event {
                    Event::Start { id, .. } | Event::Hit { id, .. } => Some(id.0 - 0x8000_0000),
                    Event::End(_) | Event::Beat { .. } | Event::Repeated { .. } => None,
                })
                .collect()
        };

        assert_eq!(numbers(95_999), [0, 1, 2, 3]);
        assert_eq!(numbers(191_999), []);
        assert_eq!(numbers(287_999), [4, 5, 6, 7]);
    }

    #[test]
    fn a_jump_keeps_the_count() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [conditioned(60, 1)]);
        let jump = |rig: &mut Rig<'_>, anchor| {
            rig.sequencer.play(
                Run { anchor, ..RUN },
                false,
                rig.sequencer.times(),
                &rig.notes,
            );
        };

        assert_eq!(rig.starts(0), [(0, 1, 60, 0)]);
        // From bar 2 of time 1 to tick 0, a pass every 384,000 samples from there.
        assert_eq!(rig.starts(200_000), []);
        jump(&mut rig, 200_000);
        assert_eq!(rig.starts(200_000), [(0, 1, 60, 0)]);
        assert_eq!(rig.starts(584_000), []);
        assert_eq!(rig.starts(968_000), [(0, 1, 60, 0)]);
        // From bar 2 of time 4, which it keeps.
        assert_eq!(rig.starts(1_552_000), []);
        jump(&mut rig, 1_552_000);
        assert_eq!(rig.starts(1_552_000), []);
        assert_eq!(rig.starts(1_936_000), [(0, 1, 60, 0)]);
    }

    /// A jump to tick 0 pressed 240 samples before `line`, a loop point, in `player`, which is at
    /// the press, and applied by `audio` once it played 480 samples past `line`, as the audio part
    /// may: the notes started in each of the 3 passes of `pass` samples from the press in both.
    fn late_jump<'a>(
        player: &mut Rig<'a>,
        audio: &mut Rig<'a>,
        line: u64,
        pass: u64,
    ) -> [Vec<usize>; 2] {
        player.starts(line - 240);
        audio.starts(line + 480);
        let (run, times) = (
            Run {
                anchor: line - 240,
                ..RUN
            },
            player.sequencer.times(),
        );
        [player, audio].map(|rig| {
            rig.sequencer.play(run, false, times, &rig.notes);
            (1..=3)
                .map(|k| rig.starts(line - 241 + k * pass).len())
                .collect()
        })
    }

    #[test]
    fn a_late_jump_keeps_the_count_of_its_press() {
        let (ram, other) = (NoteRam::boxed(), NoteRam::boxed());
        let [mut player, mut audio] = [&ram, &other].map(|ram| Rig::new(ram, [conditioned(60, 1)]));

        // Time 1 at the press, though the audio part played on into time 2.
        assert_eq!(
            late_jump(&mut player, &mut audio, 96_000, 96_000),
            [[1, 0, 1], [1, 0, 1]]
        );
    }

    #[test]
    fn a_late_jump_past_a_meter_at_bar_0_counts_as_its_press() {
        let (ram, other) = (NoteRam::boxed(), NoteRam::boxed());
        let [mut player, mut audio] = [&ram, &other].map(|ram| {
            let mut rig = Rig::with(ram, FOUR_BARS, [conditioned(60, 1)]);
            // 2 bars from the loop point, which only the audio part reaches before the jump.
            rig.sequencer.meter(
                Meter {
                    tick: 30_720,
                    bar: 0,
                    bars: 2,
                    signature: FOUR_FOUR,
                },
                &rig.notes,
            );
            rig
        });

        assert_eq!(
            late_jump(&mut player, &mut audio, 384_000, 192_000),
            [[1, 0, 1], [1, 0, 1]]
        );
    }

    #[test]
    fn stop_then_play_counts_from_1() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [conditioned(60, 1)]);
        let played: [&[u8]; 2] = [&[60], &[]];
        assert_eq!(rig.played(2), played);

        rig.sequencer.stop(|_| {});
        rig.sequencer.play(
            Run {
                anchor: 200_000,
                ..RUN
            },
            false,
            1,
            &rig.notes,
        );

        assert_eq!(rig.starts(200_000), [(0, 1, 60, 0)]);
    }

    #[test]
    fn a_switch_counts_from_1() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [conditioned(60, 1)]);

        queued(&mut rig, [conditioned(60, 1)]);
        rig.sequencer.queue(Some(Meter {
            tick: 7_680,
            bars: 1,
            ..FOUR_BARS
        }));

        let played: [&[u8]; 3] = [&[60], &[60], &[]];
        assert_eq!(rig.played(3), played);
    }

    #[test]
    fn a_shorter_length_counts_its_wrap_as_the_next_time() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(&ram, FOUR_BARS, [conditioned(60, 1)]);
        // In bar index 1.
        assert_eq!(rig.starts(100_000), [(0, 1, 60, 0)]);

        rig.sequencer.meter(
            Meter {
                tick: 15_360,
                bar: 0,
                bars: 2,
                signature: FOUR_FOUR,
            },
            &rig.notes,
        );

        // Tick 15,360 at sample 192,000 starts time 2, and 384,000 time 3.
        assert_eq!(rig.starts(383_999), []);
        assert_eq!(rig.starts(384_000), [(0, 1, 60, 0)]);
    }

    #[test]
    fn the_count_in_belongs_to_time_1() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [conditioned(60, 1)]).counting_in(0);

        assert_eq!(rig.starts(96_000), [(0, 1, 60, 0)]);
        assert_eq!(rig.starts(287_999), []);
        assert_eq!(rig.starts(288_000), [(0, 1, 60, 0)]);
    }

    #[test]
    fn velocity_strays_both_ways_and_the_same_every_replay() {
        let played = || -> Vec<u8> {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(
                &ram,
                [Note {
                    velocity: 64,
                    ..step(0)
                }],
            );
            rig.amounts.velocity = 20;
            rig.hits(200 * 96_000 - 1, 96_000)
                .into_iter()
                .map(|(_, velocity)| velocity)
                .collect()
        };
        let velocities = played();

        assert_eq!(velocities.len(), 200);
        assert!(
            velocities
                .iter()
                .all(|velocity| (44..=84).contains(velocity))
        );
        assert!(velocities.iter().any(|&velocity| velocity < 64));
        assert!(velocities.iter().any(|&velocity| velocity > 64));
        assert_eq!(played(), velocities);
    }

    #[test]
    fn a_chord_keeps_its_shape_and_its_notes_differ_in_velocity() {
        // The pitches and the velocities of each of 20 passes in C at SCALE `scale`.
        let played = |scale| -> Vec<(Vec<u8>, Vec<u8>)> {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(&ram, [60, 64, 67].map(|pitch| Note { pitch, ..step(4) }));
            rig.sequencer.set_scale(scale);
            rig.amounts = Amounts {
                velocity: 20,
                pitch: 12,
                ..Amounts::NONE
            };
            (1..=20)
                .map(|pass| {
                    rig.events(pass * 96_000 - 1)
                        .into_iter()
                        .filter_map(|event| match event {
                            Event::Start { note, .. } => Some((note.pitch, note.velocity)),
                            Event::Hit { .. }
                            | Event::End(_)
                            | Event::Beat { .. }
                            | Event::Repeated { .. } => None,
                        })
                        .unzip()
                })
                .collect()
        };

        let chromatic = played(0);
        assert!(
            chromatic
                .iter()
                .all(|(pitches, _)| *pitches == [0, 4, 7].map(|above| pitches[0] + above))
        );
        assert!(
            chromatic
                .iter()
                .any(|(pitches, _)| pitches != &chromatic[0].0)
        );
        assert!(
            chromatic.iter().any(|(_, velocities)| velocities
                .iter()
                .any(|velocity| *velocity != velocities[0]))
        );
        for (pitches, _) in played(1) {
            assert!(
                (-12..=12)
                    .any(|notes| pitches == [60, 64, 67].map(|pitch| in_scale(pitch, notes, 0, 1))),
                "{pitches:?}"
            );
        }
    }

    /// A ratcheted note strays by Timing `timing` and the other amounts, each pass another way.
    fn hits_share_one_change(timing: u8) {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, [ratchet(1_920, 480, 4, 0)]);
        rig.amounts = Amounts {
            velocity: 20,
            pitch: 12,
            length: 50,
            timing,
        };

        let gaps: Vec<u64> = (1..=20)
            .map(|pass| {
                let events = rig.events(pass * 96_000 - 1);
                let velocities: Vec<u8> = events
                    .iter()
                    .filter_map(|event| match event {
                        Event::Start { note, .. } => Some(note.velocity),
                        Event::Hit { velocity, .. } => Some(*velocity),
                        Event::End(_) | Event::Beat { .. } | Event::Repeated { .. } => None,
                    })
                    .collect();
                assert_eq!(velocities, [velocities[0]; 4]);
                let ends: Vec<Sounding> = events
                    .into_iter()
                    .filter_map(|event| match event {
                        Event::End(sounding) => Some(sounding),
                        Event::Start { .. }
                        | Event::Hit { .. }
                        | Event::Beat { .. }
                        | Event::Repeated { .. } => None,
                    })
                    .collect();
                assert_eq!(ends.len(), 4);
                assert!(ends.iter().all(|end| end.pitch == ends[0].pitch));
                let gap = ends[1].end - ends[0].end;
                assert!(
                    ends.windows(2)
                        .all(|ends| (ends[1].end - ends[0].end).abs_diff(gap) <= 1),
                    "{ends:?}"
                );
                gap
            })
            .collect();

        assert!(gaps.iter().any(|gap| gap.abs_diff(gaps[0]) > 1), "{gaps:?}");
    }

    #[test]
    fn a_ratchets_hits_share_one_change() {
        hits_share_one_change(0);
        hits_share_one_change(50);
    }

    #[test]
    fn an_erase_names_a_note_by_its_stored_pitch() {
        let straying = |ram, note| {
            let mut rig = Rig::new(ram, [note]);
            rig.amounts.pitch = 12;
            rig
        };
        let erase = |rig: &mut Rig<'_>, pitch| {
            rig.sequencer
                .erase(0, SoundNumber(1), Some(Chord::note(pitch)));
        };
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, step(4));
        erase(&mut rig, 64);
        let played = rig.played(20);
        assert!(played.iter().all(|pass| pass.len() == 1), "{played:?}");
        assert!(played.contains(&std::vec![64]), "{played:?}");

        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, step(4));
        erase(&mut rig, 60);
        assert!(rig.played(20).iter().all(Vec::is_empty));

        // Between the first hit and the second.
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, ratchet(1_920, 480, 4, 0));
        assert_ne!(rig.starts(24_100), [(0, 1, 60, 1_920)]);
        erase(&mut rig, 60);
        assert_eq!(rig.heard(95_999), [Heard::End(25_500)]);
    }

    /// The pattern 1 bar long from run tick `tick`.
    fn one_bar(tick: u64) -> Meter {
        Meter {
            tick,
            bars: 1,
            ..FOUR_BARS
        }
    }

    /// A pattern of 1 bar that strays by Timing 50.
    fn straying(ram: &NoteRam, notes: impl IntoIterator<Item = Note>) -> Rig<'_> {
        let mut rig = Rig::new(ram, notes);
        rig.amounts.timing = 50;
        rig
    }

    #[test]
    fn timing_moves_a_note_up_to_its_share_of_a_grid_step() {
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(4)]);

        let mut moved = Vec::new();
        for sample in (0..20 * 96_000).step_by(32) {
            for (start, _) in rig.sounded(sample) {
                moved.push(start as i64 - (24_000 + 96_000 * moved.len() as i64));
                let end = rig.sequencer.sounding().next().unwrap().end;
                assert!(end.abs_diff(start + 6_000) <= 32, "{start} to {end}");
            }
        }

        assert_eq!(moved.len(), 20);
        assert!(
            moved.iter().all(|by| (-3_000..=3_031).contains(by)),
            "{moved:?}"
        );
        assert!(moved.iter().any(|&by| by < -1_000), "{moved:?}");
        assert!(moved.iter().any(|&by| by > 1_000), "{moved:?}");
    }

    #[test]
    fn only_a_loop_lets_the_first_note_be_early() {
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(0)]);
        let mut start = 0;
        // Each run plays on as another time through, so its first note strays another way.
        for times in 1..=20 {
            // Counted in, so the run has ticks before the pattern's start.
            let run = Run {
                anchor: rig.sequencer.advanced,
                ..RUN
            };
            rig.sequencer.play(run, true, times, &rig.notes);
            start = run.anchor + 96_000;
            let first = rig.sounded(start + 4_000);
            assert_eq!(first.len(), 1);
            assert!(first[0].0 >= start, "{times}");
        }

        // Pass 2 on of the last run.
        let starts = rig.sounded(start + 20 * 96_000 - 4_000);
        assert_eq!(starts.len(), 19);
        assert!(
            (1..)
                .zip(&starts)
                .any(|(pass, &(sample, _))| sample < start + pass * 96_000)
        );
    }

    #[test]
    fn an_edit_neither_repeats_nor_drops_a_note() {
        for percent in [50, 75] {
            let played = |edited: bool| -> Vec<(u64, Note)> {
                let ram = NoteRam::boxed();
                let mut rig = straying(&ram, (0..16).map(step));
                // The edits of track 0 leave track 1 as it is.
                rig.switch(1, (0..16).map(step));
                rig.sequencer.set_swing(0, Swing { percent, ..SWUNG });
                (0..10 * 96_000)
                    .step_by(160)
                    .flat_map(|sample| {
                        if edited {
                            rig.edit();
                        }
                        rig.sounded(sample)
                    })
                    .collect()
            };

            assert_eq!(played(true), played(false), "{percent}");
        }
    }

    #[test]
    fn turns_and_edits_play_each_note_once() {
        for edited in [true, false] {
            let ram = NoteRam::boxed();
            let mut rig = Rig::new(
                &ram,
                [(0, 60), (4, 61), (8, 62)].map(|(k, pitch)| Note { pitch, ..step(k) }),
            );

            let starts: Vec<(u64, Note)> = (0..1_900_000 / 1_600)
                .flat_map(|turn| {
                    rig.amounts.timing = [50, 10, 0, 35, 50][turn % 5];
                    if turn % 3 == 0 {
                        let (grid, percent) =
                            [(480, 75), (480, 50), (1_920, 66), (80, 50)][turn / 3 % 4];
                        rig.sequencer.set_swing(0, Swing { grid, percent });
                    }
                    if edited {
                        rig.edit();
                    }
                    rig.sounded(1_600 * (turn as u64 + 1))
                })
                .collect();

            assert_eq!(
                [60, 61, 62].map(|pitch| starts
                    .iter()
                    .filter(|(_, note)| note.pitch == pitch)
                    .count()),
                [20; 3],
                "{edited}"
            );
        }
    }

    #[test]
    fn a_grid_turned_down_after_a_note_sounded_early_does_not_repeat_it() {
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(8)]);
        let mut early = 0;
        for pass in (0..20).map(|pass| pass * 96_000) {
            // Its place is tick 3,840, heard at 5,760.
            let swung = Swing {
                grid: 3_840,
                percent: 75,
            };
            rig.sequencer.set_swing(0, swung);
            let mut starts = rig.sounded(pass + 60_000);
            early += starts.len();

            // Heard at 3,840 now, which has passed.
            rig.sequencer.set_swing(0, unswung(80));

            starts.extend(rig.sounded(pass + 95_999));
            assert_eq!(starts.len(), 1, "{starts:?}");
        }
        assert!(early > 0);
    }

    #[test]
    fn a_switch_is_never_early_and_cuts_no_late_note() {
        for n in 1..=20 {
            let ram = NoteRam::boxed();
            let mut rig = straying(&ram, [step(0), step(15)]);
            rig.sequencer.set_swing(0, unswung(1_920));
            let end = n * 96_000;
            let before = rig.starts(end - 40_000);
            queued(
                &mut rig,
                [Note {
                    pitch: 72,
                    ..step(0)
                }],
            );
            rig.sequencer.queue(Some(one_bar(n * 7_680)));

            let after = rig.sounded(end + 20_000);

            let count = |pitch, place| {
                before
                    .iter()
                    .map(|&(_, _, pitch, place)| (pitch, place))
                    .chain(after.iter().map(|(_, note)| (note.pitch, note.place)))
                    .filter(|&played| played == (pitch, place))
                    .count() as u64
            };
            assert_eq!([count(60, 0), count(60, 7_200), count(72, 0)], [n, n, 1]);
            assert!(
                after
                    .iter()
                    .all(|&(sample, note)| note.pitch == 60 || sample >= end),
                "{after:?}"
            );
        }
    }

    /// `rig` plays `bars` bars on `grid`, and `takes_over`, given 1,088 samples before their end,
    /// which is the edit lead and two chunks, makes `step(0)` of bar 1 come there: it sounds once,
    /// on time or late. Gives whether the note there before had sounded early, silent or not.
    fn sounds_after_a_takeover(
        mut rig: Rig<'_>,
        grid: u32,
        bars: u64,
        takes_over: impl FnOnce(&mut Rig<'_>),
    ) -> bool {
        rig.sequencer.set_swing(0, unswung(grid));
        let line = bars * 96_000;
        rig.events(line - 1_088);
        takes_over(&mut rig);
        let sounded = rig
            .sequencer
            .off_place
            .iter()
            .flatten()
            .any(|(_, stray)| *stray == Stray::Sounded);

        let starts = rig.sounded(line + 12_031);

        assert_eq!(starts.len(), 1, "after {bars} bars");
        assert!(starts[0].0 >= line && starts[0].1.bar == 0, "{starts:?}");
        sounded
    }

    /// A new pattern's `step(0)` sounds after 2, 4, 6 ... 40 bars of `old` alone, though `old` had
    /// sounded early for the next bar in some of them.
    fn sounds_after_a_switch(grid: u32, old: Note) {
        let sounded = (2..=40).step_by(2).filter(|&bars| {
            let ram = NoteRam::boxed();
            sounds_after_a_takeover(straying(&ram, [old]), grid, bars, |rig| {
                queued(rig, [step(0)]);
                rig.sequencer.queue(Some(one_bar(bars * 7_680)));
            })
        });
        assert!(sounded.count() > 0);
    }

    #[test]
    fn a_switch_plays_its_first_note_after_the_same_one_sounded_early() {
        sounds_after_a_switch(480, step(0));
    }

    #[test]
    fn a_switch_plays_its_first_note_after_the_same_one_was_early_and_silent() {
        // 2:2 does not play on the odd time that would come next.
        sounds_after_a_switch(1_920, conditioned(60, 2));
    }

    #[test]
    fn a_cut_to_1_bar_plays_it_after_bar_2_was_early_and_silent() {
        // The cut comes as bar 2 would start, on an odd time, when its 2:2 does not play.
        let sounded = (1..=37).step_by(4).filter(|&bars| {
            let ram = NoteRam::boxed();
            let mut rig = Rig::with(
                &ram,
                Meter {
                    bars: 2,
                    ..FOUR_BARS
                },
                [
                    step(0),
                    Note {
                        bar: 1,
                        ..conditioned(60, 2)
                    },
                ],
            );
            rig.amounts.timing = 50;
            sounds_after_a_takeover(rig, 1_920, bars, |rig| {
                rig.sequencer.meter(one_bar(bars * 7_680), &rig.notes);
            })
        });
        assert!(sounded.count() > 0);
    }

    #[test]
    fn a_meter_that_comes_late_plays_no_note_twice() {
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(0), step(15)]);
        rig.sequencer.set_swing(0, unswung(1_920));
        let mut starts = Vec::new();
        for n in 1..=20 {
            starts.extend(rig.sounded(n * 96_000 - 1_000));
            rig.sequencer.meter(one_bar(n * 7_680), &rig.notes);
        }

        starts.extend(rig.sounded(20 * 96_000 + 20_000));

        starts.retain(|(_, note)| note.place == 0);
        assert_eq!(starts.len(), 21);
        // Some sounded before the meter came, 1,000 samples before their place.
        let mut before = 0;
        for (pass, &(sample, _)) in (0..).zip(&starts) {
            assert!(sample.abs_diff(pass * 96_000) <= 12_031, "{starts:?}");
            before += u32::from(sample + 1_000 < pass * 96_000);
        }
        assert!(before > 0);
    }

    #[test]
    fn a_pattern_shorter_than_the_reach_plays_each_note_once() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::with(
            &ram,
            Meter {
                signature: Signature { beats: 3, unit: 8 },
                ..one_bar(0)
            },
            [step(0), step(5)],
        );
        rig.amounts.timing = 50;
        rig.sequencer.set_swing(0, unswung(7_680));
        let mut starts = [0u64; 2];
        let mut play = |rig: &mut Rig<'_>, passes: u64| {
            for (_, note) in rig.sounded(passes * 36_000 - 1) {
                starts[usize::from(note.place != 0)] += 1;
            }
            starts
        };

        for passes in 1..=38 {
            let starts = play(&mut rig, passes);
            assert!(
                starts.iter().all(|starts| starts.abs_diff(passes) <= 2),
                "{starts:?} after {passes} passes"
            );
        }
        // Once the notes off their place have sounded, each count is exact.
        rig.amounts.timing = 0;
        assert_eq!(play(&mut rig, 42), [42; 2]);
    }

    #[test]
    fn a_note_muted_on_its_place_stays_silent() {
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(4)]);
        for pass in (0..20).map(|pass| pass * 96_000) {
            for (until, mute) in [(20_000, true), (24_100, false), (95_999, false)] {
                assert_eq!(rig.sounded(pass + until), []);
                rig.sequencer.mute(0, mute);
            }
        }
    }

    #[test]
    fn stop_and_a_jump_drop_the_notes_that_wait() {
        // At step 4's place in the first pass that comes to it with no start: the note waits to
        // sound late.
        let waiting = |rig: &mut Rig<'_>| -> u64 {
            (0..20)
                .map(|pass| pass * 96_000)
                .find(|pass| {
                    rig.sounded(*pass);
                    rig.sounded(pass + 24_000).is_empty()
                })
                .unwrap()
                + 24_000
        };
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(4)]);
        let place = waiting(&mut rig);
        assert_eq!(rig.sounded(place + 3_031).len(), 1);
        assert_eq!(rig.sequencer.strays, 0);

        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(4)]);
        let place = waiting(&mut rig);
        rig.sequencer.stop(|_| {});
        assert!(rig.sequencer.off_place.iter().all(Option::is_none));
        assert_eq!(rig.sounded(place + 3_031), []);

        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(4)]);
        let place = waiting(&mut rig);
        let jump = Run {
            anchor: place,
            ..RUN
        };
        rig.sequencer.play(jump, false, 1, &rig.notes);
        assert_eq!(rig.sounded(place + 20_999), []);
        assert_eq!(rig.sounded(place + 27_031).len(), 1);
    }

    #[test]
    fn a_full_table_plays_the_rest_on_their_place() {
        let ram = NoteRam::boxed();
        let mut rig = straying(
            &ram,
            (0..256).map(|n| Note {
                sound: SoundNumber(1 + n / 128),
                pitch: (n % 128) as u8,
                ..step(4)
            }),
        );
        for pass in 1..=5 {
            let mut starts = rig.sounded(pass * 96_000 - 1);
            assert_eq!(starts.len(), 256);
            starts.sort_by_key(|(_, note)| note.key());
            starts.dedup_by_key(|(_, note)| note.key());
            assert_eq!(starts.len(), 256);
        }
    }

    #[test]
    fn one_long_advance_plays_what_short_ones_do() {
        // At Timing 1 many notes of a chord sound at one sample.
        for (swing, timing) in [(SWUNG, 50), (unswung(1_920), 50), (unswung(1_920), 1)] {
            let played = |by: usize| -> Vec<Event> {
                let chords = || {
                    (0..16).flat_map(|k| [60, 64, 67, 71].map(|pitch| Note { pitch, ..step(k) }))
                };
                let ram = NoteRam::boxed();
                let mut rig = Rig::new(&ram, chords());
                rig.amounts.timing = timing;
                rig.switch(1, chords());
                rig.sequencer.set_swing(0, swing);
                queued(&mut rig, [step(0), step(3)]);
                rig.sequencer.queue(Some(one_bar(10 * 7_680)));
                (0..=15 * 96_000)
                    .step_by(by)
                    .flat_map(|sample| rig.events(sample))
                    .collect()
            };

            assert!(played(15 * 96_000) == played(32), "{swing:?}, {timing}");
        }
    }

    #[test]
    fn at_one_tick_the_tracks_and_a_tracks_notes_off_their_place_go_in_order() {
        let at = |place, pitch| Note {
            place,
            pitch,
            ..step(0)
        };
        let ram = NoteRam::boxed();
        // At Timing 1 track 0's notes, one on each tick, stay on their place.
        let mut rig = Rig::new(&ram, (0..80).chain(7_600..7_680).map(|place| at(place, 60)));
        rig.amounts.timing = 1;
        rig.sequencer.set_swing(0, unswung(80));
        rig.switch(
            1,
            [0, 7_679]
                .into_iter()
                .flat_map(|place| (0..64).map(move |pitch| at(place, pitch))),
        );
        rig.sequencer.set_swing(1, unswung(7_680));
        rig.starts(0);
        let mut shared = 0;

        for tick in 1..3 * 7_680 {
            let starts = rig.starts(tick * 25 / 2);
            let track = |start: Option<&(u8, _, _, _)>| start.map(|start| start.0);
            shared += usize::from(track(starts.first()) != track(starts.last()));

            // The old pass's notes come before the next one's.
            assert!(
                starts.is_sorted_by_key(|&(track, _, pitch, place)| (
                    track,
                    u64::from(place) == tick % 7_680,
                    Reverse(place),
                    pitch
                )),
                "{tick}: {starts:?}"
            );
        }
        assert!(shared > 0, "no tick starts notes of both tracks");
    }

    #[test]
    fn notes_whose_early_tick_has_passed_go_at_once_in_order() {
        let ram = NoteRam::boxed();
        let mut rig = Rig::new(&ram, (8..16).map(step));
        rig.switch(1, (8..16).map(step));
        assert_eq!(rig.starts(45_000), []);

        rig.amounts.timing = 50;
        for track in [0, 1] {
            rig.sequencer.set_swing(track, unswung(7_680));
        }

        // The next tick's sample.
        let starts = rig.starts(45_012);
        assert!(starts.iter().any(|&(track, ..)| track == 1), "{starts:?}");
        assert!(
            starts.is_sorted_by_key(|&(track, _, _, place)| (track, place)),
            "{starts:?}"
        );
    }

    #[test]
    fn a_dropped_switch_lets_the_early_note_it_held_back_sound_once() {
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(0)]);
        rig.sequencer.set_swing(0, unswung(1_920));
        let mut held_back = 0;
        for pass in 1..=20 {
            let place = pass * 96_000;
            rig.sounded(place - 12_100);
            // Within the note's reach, so it can have sounded or be found and wait.
            let before = rig.sounded(place - 10_000).len();
            rig.sequencer.queue(Some(one_bar(pass * 7_680)));
            assert_eq!(rig.sounded(place - 1_000), []);
            rig.sequencer.queue(None);

            let starts = rig.sounded(place - 960);
            for &(start, _) in &starts {
                held_back += 1;
                let end = rig.sequencer.sounding().next().unwrap().end;
                assert!(end.abs_diff(start + 6_000) <= 32, "{start} to {end}");
            }

            let after = rig.sounded(place + 12_031).len();
            assert_eq!(before + starts.len() + after, 1);
        }
        assert!(held_back > 0);
    }

    #[test]
    fn a_deleted_note_that_sounded_early_is_forgotten_past_its_place() {
        let ram = NoteRam::boxed();
        let mut rig = straying(&ram, [step(4)]);
        let place = (0..20)
            .map(|pass| pass * 96_000 + 24_000)
            .find(|place| {
                rig.sounded(place - 4_000);
                rig.sounded(place - 500).len() == 1
            })
            .unwrap();

        rig.switch(0, []);
        rig.sounded(place - 400);
        // Put back before its place, it does not sound again.
        rig.switch(0, [step(4)]);
        assert_eq!(rig.sounded(place - 300), []);
        rig.switch(0, []);

        assert_eq!(rig.sounded(place + 12_000), []);
        assert!(rig.sequencer.off_place.iter().all(Option::is_none));
    }
}
