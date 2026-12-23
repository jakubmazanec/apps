use super::view::Screen;
use crate::input::STEPS;
use crate::param::{
    ARP_MODE, ATTACK, CHOKE_GROUP, CHORD, COUNT_IN, CUTOFF, DECAY, DELAY_FEEDBACK, DELAY_LEVEL,
    DELAY_PING_PONG, DELAY_TIME, DELAY_TONE, END, ENVELOPE_AMOUNT, Entry, FILTER_ATTACK,
    FILTER_DECAY, FILTER_RELEASE, FILTER_SUSTAIN, FILTER_TYPE, FILTER_VELOCITY, FINE_TUNE, GLIDE,
    GLIDE_TIME, GRID, KEY, KEY_FOLLOW, LEVEL, LOOP, LOOP_END, LOOP_START, MASTER_LEVEL, METRONOME,
    METRONOME_LEVEL, MODE, NOISE_LEVEL, OSCILLATOR_2_FINE_TUNE, OSCILLATOR_2_INTERVAL,
    OSCILLATOR_2_LEVEL, PAN, PITCH_AMOUNT, PITCH_DECAY, PLAY_MODE, ParamId, QUANTIZE,
    RANDOM_LENGTH, RANDOM_PITCH, RANDOM_TIMING, RANDOM_VELOCITY, RANGE, RELEASE, REPEAT,
    REPEAT_LENGTH, RESONANCE, REVERB_DECAY, REVERB_LEVEL, REVERB_PRE_DELAY, REVERB_TONE, REVERSE,
    ROOT_NOTE, SCALE, SHAPE, SPREAD, START, SUB_LEVEL, SUSTAIN, SWING, TEMPO, TRANSPOSE, TRIGGER,
    VELOCITY, VOLUME_VELOCITY, WAVE,
};
use crate::project::pool::{Engine, Sound};
use crate::project::track::{Effect, Slot};

/// What an item of a page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    /// A value of the master list.
    Param(ParamId),
    /// The Pad page's Sound: the selected pad's sound, which OK changes in the sound picker.
    PadSound,
    /// The Pad page's Copy: how many pads use the selected pad's sound. OK gives the pad its own
    /// copy of it.
    PadCopy,
    /// The Pad page's Engine: the selected sound's engine, which OK changes in the Engine picker.
    PadEngine,
    /// The Sample page's Sample: the name of the sound's file, which OK changes in the sample
    /// picker.
    SampleFile,
    /// "Library": how much of the sample RAM the library takes, in text and in its bar. It is not
    /// set.
    LibraryMeter,
    /// "Note memory": how much of the note memory the blocks in use take, in text and in its bar.
    /// It is not set.
    NoteMeter,
    /// "Length": the current pattern's length, which OK changes in the Length picker (S10).
    Length,
    /// "Signature": the project's time signature, which OK changes in the Signature picker (S11).
    Signature,
    /// The NOTE strip's "Pitch": the held notes' pitches, by the Root note's names (S13).
    NotePitch,
    /// The NOTE strip's "Velocity": the held notes' velocities (S13).
    NoteVelocity,
    /// The NOTE strip's "Length": the held notes' lengths as fractions of a whole note (S13).
    NoteLength,
    /// The NOTE strip's "Position": how many grid steps the held notes lie from where their steps
    /// showed at their press (S13).
    NotePosition,
    /// The cell's menu's "Condition": when its notes play (Groove S11).
    NoteCondition,
    /// The cell's menu's "Ratchet": its notes' hits, 1 to 8 (Groove S11).
    NoteRatchet,
    /// The cell's menu's "Shape": the loudness of the hits of its notes that have more than 1
    /// (Groove S11).
    NoteShape,
    /// The cell's menu's "Nudge": how many ticks its notes were nudged (Groove S13).
    NoteNudge,
    /// MIX's "Track n": the level of track `n` (0 to 3). Its name says "muted" while the track is.
    TrackLevel(u8),
    /// FX Chain's tiles: the current track's six slots in chain order, the cursor's on
    /// `View::fx_slot` (S15).
    Chain,
    /// FX Chain's "Type": the effect of slot `View::fx_slot`, which OK changes in the Type picker.
    SlotType,
    /// FX Chain's "Move": the place of slot `View::fx_slot`, 1 to 6.
    SlotMove,
    /// The Keys page's "Octave": the current track's octave, 0 to 8, shown as its number (S3).
    Octave,
    /// The Keys page's "Shape": the current track's own chord shape as the names of its notes
    /// counted from C, which no encoder holds (S13). OK on it waits for a chord to store (S15).
    Shape,
    /// The Repeat page's "Keep": how many repeats the current track keeps running, which no
    /// encoder holds. OK on it waits for hits to keep running (S17, answer 3).
    Keep,
}

/// An item of a page and the encoder that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemDef {
    pub kind: ItemKind,
    /// The encoder's index, 0 to 3, as encoder inputs count them. The page and the strip show its
    /// number, 1 to 4.
    pub encoder: Option<u8>,
}

/// A picture that a page shows at the right of its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// The current track's 12 pads, each with its sound's name.
    Pads,
    /// The peaks of the sound's file about a faint middle line, with its Start and End marks.
    Waveform,
    /// The filter's response at its mode, cutoff and resonance, with a faint line at the cutoff.
    FilterCurve,
    /// The shape of an envelope, from its four entries.
    Envelope {
        attack: ParamId,
        decay: ParamId,
        sustain: ParamId,
        release: ParamId,
    },
}

/// A page of a screen: its name, its items from the top and its picture, where one helps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageDef {
    pub name: &'static str,
    pub items: &'static [ItemDef],
    pub picture: Option<Picture>,
}

/// The most pages a screen has: SOUND's.
pub const MOST_PAGES: usize = 8;

/// A screen's pages by value, as FX's follow the current track's slots (S17). It derefs to the
/// pages in order.
#[derive(Clone, Copy)]
pub struct Pages {
    /// The pages, then copies of an empty slot's page.
    pages: [PageDef; MOST_PAGES],
    count: usize,
}

impl core::ops::Deref for Pages {
    type Target = [PageDef];

    fn deref(&self) -> &[PageDef] {
        &self.pages[..self.count]
    }
}

/// The screen that MENU + each step shows, for the screens that exist so far.
pub const MENU: [Option<Screen>; STEPS as usize] = {
    let mut menu = [None; STEPS as usize];
    menu[0] = Some(Screen::Step);
    menu[1] = Some(Screen::Roll);
    menu[2] = Some(Screen::Sound);
    menu[3] = Some(Screen::Fx);
    menu[4] = Some(Screen::Mix);
    menu[5] = Some(Screen::Pool);
    menu[6] = Some(Screen::Project);
    menu[7] = Some(Screen::Settings);
    menu[8] = Some(Screen::Pattern);
    menu[9] = Some(Screen::Samples);
    menu
};

/// The library meter, which no encoder holds: the Dev page's item, POOL's and SAMPLES' above the
/// strip.
pub const LIBRARY_METER: ItemDef = ItemDef {
    kind: ItemKind::LibraryMeter,
    encoder: None,
};
/// The note memory meter, the Dev page's item under the library meter, which no encoder holds.
const NOTE_METER: ItemDef = ItemDef {
    kind: ItemKind::NoteMeter,
    encoder: None,
};

/// The Pad page's Sound, on encoder 1.
const PAD_SOUND: ItemDef = ItemDef {
    kind: ItemKind::PadSound,
    encoder: Some(0),
};
/// The Pad page's Copy, on encoder 2.
const PAD_COPY: ItemDef = ItemDef {
    kind: ItemKind::PadCopy,
    encoder: Some(1),
};
/// The Pad page's Engine, on encoder 3.
const PAD_ENGINE: ItemDef = ItemDef {
    kind: ItemKind::PadEngine,
    encoder: Some(2),
};

/// The value `entry` as an item, on encoder `encoder` where it has one.
const fn item(entry: Entry, encoder: Option<u8>) -> ItemDef {
    ItemDef {
        kind: ItemKind::Param(entry.id),
        encoder,
    }
}

/// The Pad page while the selected pad has a sound.
const PAD: PageDef = PageDef {
    name: "Pad",
    items: &[PAD_SOUND, PAD_COPY, PAD_ENGINE],
    picture: Some(Picture::Pads),
};
/// The Pad page of a sound selected on no pad, as POOL selects it: Engine alone (S10).
const NO_PAD: PageDef = PageDef {
    items: &[PAD_ENGINE],
    ..PAD
};
const SAMPLE: PageDef = PageDef {
    name: "Sample",
    items: &[
        ItemDef {
            kind: ItemKind::SampleFile,
            encoder: Some(0),
        },
        item(START, Some(1)),
        item(END, Some(2)),
        item(LOOP, Some(3)),
        item(LOOP_START, None),
        item(LOOP_END, None),
        item(REVERSE, None),
        item(ROOT_NOTE, None),
    ],
    picture: Some(Picture::Waveform),
};
const SYNTH: PageDef = PageDef {
    name: Engine::Synth.page_name(),
    items: &[
        item(WAVE, Some(0)),
        item(SHAPE, Some(1)),
        item(SPREAD, Some(2)),
        item(SUB_LEVEL, Some(3)),
        item(NOISE_LEVEL, None),
        item(OSCILLATOR_2_LEVEL, None),
        item(OSCILLATOR_2_INTERVAL, None),
        item(OSCILLATOR_2_FINE_TUNE, None),
    ],
    picture: None,
};
const FILTER: PageDef = PageDef {
    name: "Filter",
    items: &[
        item(MODE, Some(0)),
        item(CUTOFF, Some(1)),
        item(RESONANCE, Some(2)),
        item(ENVELOPE_AMOUNT, Some(3)),
        item(KEY_FOLLOW, None),
        item(FILTER_VELOCITY, None),
        item(FILTER_TYPE, None),
    ],
    picture: Some(Picture::FilterCurve),
};
const FILTER_ENVELOPE: PageDef = PageDef {
    name: "Filter envelope",
    items: &[
        item(FILTER_ATTACK, Some(0)),
        item(FILTER_DECAY, Some(1)),
        item(FILTER_SUSTAIN, Some(2)),
        item(FILTER_RELEASE, Some(3)),
    ],
    picture: Some(Picture::Envelope {
        attack: FILTER_ATTACK.id,
        decay: FILTER_DECAY.id,
        sustain: FILTER_SUSTAIN.id,
        release: FILTER_RELEASE.id,
    }),
};
const VOLUME_ENVELOPE: PageDef = PageDef {
    name: "Volume envelope",
    items: &[
        item(ATTACK, Some(0)),
        item(DECAY, Some(1)),
        item(SUSTAIN, Some(2)),
        item(RELEASE, Some(3)),
        item(VOLUME_VELOCITY, None),
        item(LEVEL, None),
        item(PAN, None),
    ],
    picture: Some(Picture::Envelope {
        attack: ATTACK.id,
        decay: DECAY.id,
        sustain: SUSTAIN.id,
        release: RELEASE.id,
    }),
};
const VOICE: PageDef = PageDef {
    name: "Voice",
    items: &[
        item(PLAY_MODE, Some(0)),
        item(GLIDE_TIME, Some(1)),
        item(GLIDE, Some(2)),
        item(TRIGGER, Some(3)),
        item(CHOKE_GROUP, None),
    ],
    picture: None,
};
const PITCH: PageDef = PageDef {
    name: "Pitch",
    items: &[
        item(TRANSPOSE, Some(0)),
        item(FINE_TUNE, Some(1)),
        item(PITCH_AMOUNT, Some(2)),
        item(PITCH_DECAY, Some(3)),
    ],
    picture: None,
};
const RANDOM: PageDef = PageDef {
    name: "Random",
    items: &[
        item(RANDOM_VELOCITY, Some(0)),
        item(RANDOM_TIMING, Some(1)),
        item(RANDOM_PITCH, Some(2)),
        item(RANDOM_LENGTH, Some(3)),
    ],
    picture: None,
};

/// PATTERN's Timing page: Tempo on encoder 1, Grid on 2, Swing on 3 and Quantize on 4 (S4).
pub(super) const TIMING: PageDef = PageDef {
    name: "Timing",
    items: &[
        item(TEMPO, Some(0)),
        item(GRID, Some(1)),
        item(SWING, Some(2)),
        item(QUANTIZE, Some(3)),
    ],
    picture: None,
};

/// PATTERN's Bars page: Length on encoder 1 and Signature on 2 (S4).
const BARS: PageDef = PageDef {
    name: "Bars",
    items: &[
        ItemDef {
            kind: ItemKind::Length,
            encoder: Some(0),
        },
        ItemDef {
            kind: ItemKind::Signature,
            encoder: Some(1),
        },
    ],
    picture: None,
};

/// PATTERN's Patterns page: it has no items, as its rows are the project's patterns (S6).
pub(super) const PATTERNS: PageDef = PageDef {
    name: "Patterns",
    items: &[],
    picture: None,
};

/// PATTERN's Repeat page: Repeat, which no encoder holds, then Grid on encoder 1, Mode on 2, Range
/// on 3 and Length on 4, then Keep, which no encoder holds either (S17). REPEAT held holds the four
/// on encoders as a strip (S18).
pub(super) const REPEAT_PAGE: PageDef = PageDef {
    name: "Repeat",
    items: &[
        item(REPEAT, None),
        item(GRID, Some(0)),
        item(ARP_MODE, Some(1)),
        item(RANGE, Some(2)),
        item(REPEAT_LENGTH, Some(3)),
        ItemDef {
            kind: ItemKind::Keep,
            encoder: None,
        },
    ],
    picture: None,
};

/// PATTERN's Keys page: Key on encoder 1, Scale on 2, Chord on 3 and Octave on 4, then the own
/// shape, which no encoder holds (S13). PADS/KEYS holds its first four items as a strip (S12).
pub(super) const KEYS: PageDef = PageDef {
    name: "Keys",
    items: &[
        item(KEY, Some(0)),
        item(SCALE, Some(1)),
        item(CHORD, Some(2)),
        ItemDef {
            kind: ItemKind::Octave,
            encoder: Some(3),
        },
        ItemDef {
            kind: ItemKind::Shape,
            encoder: None,
        },
    ],
    picture: None,
};

/// Track `track`'s level on the encoder of its number, as MIX holds it.
const fn track_level(track: u8) -> ItemDef {
    ItemDef {
        kind: ItemKind::TrackLevel(track),
        encoder: Some(track),
    }
}

/// MIX's one page, which has no name (S7): the four track levels on encoders 1 to 4, then the
/// master level, which no encoder holds.
const MIX: PageDef = PageDef {
    name: "",
    items: &[
        track_level(0),
        track_level(1),
        track_level(2),
        track_level(3),
        item(MASTER_LEVEL, None),
    ],
    picture: None,
};

/// FX's Chain page (S15): the slots' tiles, which no encoder holds, then Type on encoder 1 and Move
/// on 2.
const CHAIN: PageDef = PageDef {
    name: "Chain",
    items: &[
        ItemDef {
            kind: ItemKind::Chain,
            encoder: None,
        },
        ItemDef {
            kind: ItemKind::SlotType,
            encoder: Some(0),
        },
        ItemDef {
            kind: ItemKind::SlotMove,
            encoder: Some(1),
        },
    ],
    picture: None,
};
/// A delay slot's page (S16): Time, Feedback, Tone and Level on encoders 1 to 4.
const DELAY: PageDef = PageDef {
    name: Effect::Delay.name(),
    items: &[
        item(DELAY_TIME, Some(0)),
        item(DELAY_FEEDBACK, Some(1)),
        item(DELAY_TONE, Some(2)),
        item(DELAY_PING_PONG, None),
        item(DELAY_LEVEL, Some(3)),
    ],
    picture: None,
};
/// A reverb slot's page (S16): Decay, Tone, Pre-delay and Level on encoders 1 to 4.
const REVERB: PageDef = PageDef {
    name: Effect::Reverb.name(),
    items: &[
        item(REVERB_DECAY, Some(0)),
        item(REVERB_TONE, Some(1)),
        item(REVERB_PRE_DELAY, Some(2)),
        item(REVERB_LEVEL, Some(3)),
    ],
    picture: None,
};
/// An empty slot's page, which has no items (S16).
const EMPTY_SLOT: PageDef = PageDef {
    name: "–",
    items: &[],
    picture: None,
};

/// The lines of the cell's context menu: Pitch, Velocity, Length and Position on encoders 1 to 4,
/// which are the NOTE strip's items while steps are held too (S12), then Condition, Ratchet, Shape
/// and Nudge, which no encoder holds (Groove).
pub(super) const NOTE: [ItemDef; 8] = [
    ItemDef {
        kind: ItemKind::NotePitch,
        encoder: Some(0),
    },
    ItemDef {
        kind: ItemKind::NoteVelocity,
        encoder: Some(1),
    },
    ItemDef {
        kind: ItemKind::NoteLength,
        encoder: Some(2),
    },
    ItemDef {
        kind: ItemKind::NotePosition,
        encoder: Some(3),
    },
    ItemDef {
        kind: ItemKind::NoteCondition,
        encoder: None,
    },
    ItemDef {
        kind: ItemKind::NoteRatchet,
        encoder: None,
    },
    ItemDef {
        kind: ItemKind::NoteShape,
        encoder: None,
    },
    ItemDef {
        kind: ItemKind::NoteNudge,
        encoder: None,
    },
];

/// SOUND's pages for a sound: `pad`, the page of its engine, then those of its chain, voice, pitch
/// and random amounts.
const fn sound_pages(pad: PageDef, engine: PageDef) -> [PageDef; MOST_PAGES] {
    [
        pad,
        engine,
        FILTER,
        FILTER_ENVELOPE,
        VOLUME_ENVELOPE,
        VOICE,
        PITCH,
        RANDOM,
    ]
}

/// The pages of `screen` in the order of their steps under PAGE, while `sound` is the selected
/// sound of the current track, `pad` says whether the track has a selected pad and `slots` are the
/// track's effect slots. STEP and ROLL have none of their own: PAGE there acts on SOUND's pages.
/// SAMPLES, POOL and PROJECT have none.
///
/// SOUND works on the track's selected pad: its Pad page, then the page of the sound's engine
/// (Sample or Synth) and the pages of its chain, its voice, its pitch and its random amounts. While
/// that pad is empty there is no sound to copy or to shape, and SOUND has only the Pad page with its
/// Sound item. A sound selected on no pad has no pad to put a sound on or to copy to, so its Pad page
/// holds Engine alone, on encoder 3. FX has its Chain page, then a page for each slot in chain order,
/// its effect's or an empty slot's (S16). PATTERN has its Timing, Bars, Patterns, Repeat and Keys
/// pages and MIX its one page.
pub fn pages(screen: Screen, sound: Option<&Sound>, pad: bool, slots: &[Slot; 6]) -> Pages {
    let pages: &[PageDef] = match screen {
        Screen::Step | Screen::Roll | Screen::Pool | Screen::Project | Screen::Samples => &[],
        Screen::Fx => {
            return Pages {
                pages: core::array::from_fn(|page| match page {
                    0 => CHAIN,
                    _ => match slots.get(page - 1).map(|slot| slot.effect) {
                        None | Some(Effect::Empty) => EMPTY_SLOT,
                        Some(Effect::Delay) => DELAY,
                        Some(Effect::Reverb) => REVERB,
                    },
                }),
                count: 1 + slots.len(),
            };
        }
        Screen::Mix => &[MIX],
        Screen::Sound => match (sound.map(|sound| &sound.engine), pad) {
            (Some(Engine::Sample(_)), true) => &const { sound_pages(PAD, SAMPLE) },
            (Some(Engine::Sample(_)), false) => &const { sound_pages(NO_PAD, SAMPLE) },
            (Some(Engine::Synth), true) => &const { sound_pages(PAD, SYNTH) },
            (Some(Engine::Synth), false) => &const { sound_pages(NO_PAD, SYNTH) },
            (None, _) => &[PageDef {
                items: &[PAD_SOUND],
                ..PAD
            }],
        },
        Screen::Settings => &[
            PageDef {
                name: "Playing",
                items: &[
                    ItemDef {
                        kind: ItemKind::Param(VELOCITY.id),
                        encoder: Some(0),
                    },
                    ItemDef {
                        kind: ItemKind::Param(METRONOME.id),
                        encoder: Some(1),
                    },
                    ItemDef {
                        kind: ItemKind::Param(METRONOME_LEVEL.id),
                        encoder: Some(2),
                    },
                    ItemDef {
                        kind: ItemKind::Param(COUNT_IN.id),
                        encoder: Some(3),
                    },
                ],
                picture: None,
            },
            PageDef {
                name: "Dev",
                items: &[LIBRARY_METER, NOTE_METER],
                picture: None,
            },
        ],
        Screen::Pattern => &[TIMING, BARS, PATTERNS, REPEAT_PAGE, KEYS],
    };
    let mut all = [EMPTY_SLOT; MOST_PAGES];
    all[..pages.len()].copy_from_slice(pages);
    Pages {
        pages: all,
        count: pages.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::label::Label;
    use crate::library::FileId;
    use crate::project::pool::{SOUND_DEFAULTS, Sample, SoundNumber};
    use crate::project::track::Track;

    /// A new track's slots: a delay, a reverb and four empty slots.
    const SLOTS: [Slot; 6] = Track::new().slots;

    #[test]
    fn each_encoder_holds_at_most_one_item_of_a_page() {
        let synth = Sound {
            number: SoundNumber(1),
            name: Label::new(),
            engine: Engine::Synth,
            values: SOUND_DEFAULTS,
            notes: 0,
            on_tracks: [0; 4],
        };
        let sample = Sound {
            engine: Engine::Sample(Sample::File(FileId(0))),
            ..synth
        };
        for (screen, sound) in Screen::ALL.into_iter().flat_map(|screen| {
            [
                (screen, None),
                (screen, Some(&synth)),
                (screen, Some(&sample)),
            ]
        }) {
            for page in [true, false]
                .into_iter()
                .flat_map(|pad| pages(screen, sound, pad, &SLOTS).to_vec())
            {
                for encoder in 0..4 {
                    let holding = page
                        .items
                        .iter()
                        .filter(|item| item.encoder == Some(encoder));
                    assert!(holding.count() <= 1, "{} encoder {encoder}", page.name);
                }
                assert!(
                    page.items
                        .iter()
                        .all(|item| item.encoder.is_none_or(|encoder| encoder < 4)),
                    "{}",
                    page.name
                );
            }
        }
    }

    #[test]
    fn fx_has_its_chain_and_six_slot_pages() {
        assert_eq!(pages(Screen::Fx, None, true, &SLOTS).len(), 7);
    }

    #[test]
    fn settings_playing_holds_velocity_metronome_its_level_and_count_in() {
        assert_eq!(
            pages(Screen::Settings, None, true, &SLOTS)[0].items,
            [
                item(VELOCITY, Some(0)),
                item(METRONOME, Some(1)),
                item(METRONOME_LEVEL, Some(2)),
                item(COUNT_IN, Some(3)),
            ]
        );
    }

    #[test]
    fn pattern_has_its_repeat_page_before_keys() {
        let names = pages(Screen::Pattern, None, true, &SLOTS)
            .iter()
            .map(|page| page.name)
            .collect::<std::vec::Vec<_>>();

        assert_eq!(names, ["Timing", "Bars", "Patterns", "Repeat", "Keys"]);
    }

    #[test]
    fn the_pad_page_of_a_sound_on_no_pad_holds_engine_only() {
        let synth = Sound {
            number: SoundNumber(1),
            name: Label::new(),
            engine: Engine::Synth,
            values: SOUND_DEFAULTS,
            notes: 0,
            on_tracks: [0; 4],
        };
        let sample = Sound {
            engine: Engine::Sample(Sample::File(FileId(0))),
            ..synth
        };
        for sound in [&synth, &sample] {
            let on_a_pad = pages(Screen::Sound, Some(sound), true, &SLOTS);
            let on_no_pad = pages(Screen::Sound, Some(sound), false, &SLOTS);

            assert_eq!(
                on_no_pad[0],
                PageDef {
                    items: &[ItemDef {
                        kind: ItemKind::PadEngine,
                        encoder: Some(2),
                    }],
                    ..on_a_pad[0]
                }
            );
            // The other five pages stay.
            assert_eq!(on_no_pad[1..], on_a_pad[1..]);
        }
    }
}
