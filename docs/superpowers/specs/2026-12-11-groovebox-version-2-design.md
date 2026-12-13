# Groovebox part 1, version 2 – the remaining features

Status: overview. Version 1 (Milestones 1 to 5) is built. Version 2 builds every remaining feature in
the browser before any hardware is chosen, so that the features decide what the hardware needs
**(decided)**. This document gathers in one place every feature that version 1's specs put off,
the owner's decisions on EP-133 features that no spec listed, and what version 2 will tell the
electronics. See [the project overview](./2026-10-25-groovebox-overview.md) for the whole picture
and [version 1's overview](./2026-10-26-groovebox-core-browser-design.md) for what is built.

The marks are version 1's: **(decided)** for the owner's decisions, **(my call)** for a default not
yet confirmed, **(open)** for a question still to be answered. The decisions below were taken on
2026-12-10 and 2026-12-11, after research in Teenage Engineering's EP-133 guide.

## Why version 2 comes before the hardware

Each feature puts a demand on the hardware: recording needs inputs and a microphone preamp, sound
engines and stretching need processing power, MIDI needs sockets, and pressure needs pads that
measure it. Choosing parts before the features are known would be guessing **(decided)**. The
companion (part 2) moves last, after the electronics and the enclosure, since it needs a real
device to connect to **(decided)**.

## How version 2 is built

Unlike version 1, whose six specs were all written before any plan, each milestone gets its own
design spec, brainstormed just before it is built and then split into plans **(decided)**. Each
design can then use what playing with the earlier milestones taught. This document lists everything
ahead, so a milestone's brainstorm can look at the features that later share its data (automation,
song mode and recording a jam all touch what a pattern holds). Each spec writes down what it changes
in the existing specs, as version 1's specs did.

### Milestones

Numbered on from version 1's five, in the order they are built **(decided)**:

6. **Groove:** swing, the changeable grid, note repeat and the arpeggiator, scales and chords, step
   extras (probability or conditions, ratchets, micro-timing), randomization, tap tempo
   ([design](./2026-12-13-groovebox-groove-design.md)).
7. **Pattern shape:** per-track lengths, time signatures per pattern, growing while recording, hidden
   notes and CROP, looping part of a pattern, when a pattern switch happens, more levels of undo.
8. **Movement:** modulation, automation with mutes, editing pressure.
9. **Songs:** song mode and pattern chaining, recording a live jam.
10. **Record it:** recording from the microphone or line input, resampling, the live input through a
    track's effects, USB audio (in the browser, the computer's audio as one more input).
11. **Work with samples:** chopping in its three ways, stretching to the tempo, both kinds of tempo
    detection, AIFF import.
12. **MIDI:** the deep research first, then MIDI out per sound with the MIDI engine, MIDI clock in and
    out.
13. **More sounds:** the engines in the Sound spec's order, the ladder and 303-style filters.
14. **More effects:** the new effect types, the master compressor.
15. **Names and graphics:** typing names, richer screen graphics.

Groove and Pattern shape come first: they decide what a note and a pattern hold, and Movement and
Songs record into patterns, so these are designed once instead of reworked (2026-12-12). Movement
comes before Songs, since recording a jam needs automation and mutes. Record it comes before Work
with samples, since matching the tempo to incoming music needs an input to listen to. Recording no
longer has to come first: it is required on the device and shapes the input hardware, but no
hardware is chosen until version 2 is done.

## Features

### Sequencing

From Workflow B's "Later" list **(decided)**:

- **Per-track lengths** (polymeter), as a setting.
- **Growing while recording,** as a setting that chooses between growing and a fixed loop.
- **Swing.** Applied as the pattern plays, never written into notes.
- **Step extras:** probability or conditions, ratchets and micro-timing.
- **When a pattern switch happens:** at once or at the end of the pattern, as a choice.
- **Scales and chords** in KEYS mode.
- **A changeable grid** from 1/1 to 1/64, triplets included.
- **Note repeat and an arpeggiator,** at the grid's rate.
- **Automation:** knob movements recorded into the pattern (Workflow B's "Automation, later"). Mute
  presses are recorded too **(decided)**, perhaps switched on and off by a setting **(open)**.
- **Randomization** of note values as the pattern plays, from seeds, never written back.
- **Hidden notes and CROP:** notes kept when a bar or pattern gets shorter.
- **Time signatures per pattern.**
- **Editing pressure,** once modulation makes it audible.
- **More than one level of undo.**

Added on 2026-12-11:

- **Looping part of a pattern while it plays:** the playhead repeats a part of the pattern, so it
  costs no memory **(decided)**. It is designed thoroughly on its own, not copied from the EP-133,
  whose LOOP (SHIFT + TEMPO, knob X slides it, knob Y sets its length) is only a starting point
  **(decided)**.
- **Tap tempo:** hold TEMPO and tap another button in time; the strip shows the tempo while you tap
  **(decided)**. The TEMPO tap keeps the metronome (Workflow B). OK is the proposed button, if it is
  free while TEMPO is held **(my call)**. The menu path is tapping OK with the cursor on TEMPO.

### Songs

- **Song mode and pattern chaining.** A non-goal of version 1 **(decided)**; how songs are built is
  designed with it.
- **Recording a live jam** **(decided)**: a jam played live can be recorded and played back as it
  was performed, with its notes, knob turns and mutes, and its pattern switches **(my call, as it
  follows from the goal)**. Resampling already records a jam as sound; this records it as actions
  that can still be edited. How it relates to automation in patterns and to song mode is designed
  with them.

### Recording and input

- **Recording from a microphone or line input, and resampling** **(decided)**. Required on the
  device. Whether long recordings get more RAM or a streaming path is decided here, with the
  hardware (Foundation).
- **Always full quality:** recordings are stored at 48 kHz and 16 bits like every sample; there is no
  lower recording rate **(decided)**. A lo-fi sound comes from the bit-crusher (see "Sound").
- **The live input through a track's effects:** you choose a track, and the input goes through its
  effect slots, level and mute as if it were one of the track's sounds **(decided)**.
- **USB audio, stereo in and out:** the device shows up as a sound card on a computer or phone; USB
  is one more recording source and can go through a track's effects like the live input
  **(decided)**. In the browser, the computer's audio is offered as one more input.
- **Tempo detection, both kinds** **(decided)**: matching the project's tempo to incoming music, and
  a guess of each sample's BPM and length in bars when it comes in, which fills the stretch setting.

### Samples

- **Chopping a sample across pads** **(decided)**: CHOP makes one new sound per slice, each pointing
  at the same file with its own Start and End, and puts them on the track's pads. Three ways to cut:
  equal slices (the count set with − and +), the loudest hits, and live chop (each pad press while
  the sample plays starts the next slice).
- **Stretching to the tempo** **(decided)**: while playing, with the pitch kept, so tempo changes
  are followed at once. A new Sample-page setting: Off, BPM (the sample's own tempo) or Bars (how
  many bars it fills).
- **AIFF import** (Sound).

### Sound

From the Sound spec, the engines in its suggested order:

- **Engines:** multisample zones (instrument sounds and drum kits with several recordings per sound),
  drum models, layers (up to 3 per sound), acid (303-style filter, accent and slide), FM with 4
  operators, wavetable, then macro oscillators, physical modelling and granular.
- **Filter types:** ladder and 303-style, beside the state-variable filter.
- **Effect types:** distortion, fuzz and bit crushing; chorus, phaser and flanger; a tape-style delay
  with a pitch glide when its time changes; a plate reverb. The bit-crusher also lowers the sample
  rate, for the lo-fi sound that lower recording rates would have given **(decided)**.
- **A master compressor.**

From the Foundation spec:

- **Modulation:** parameters read through one step that will add modulation; the home value is
  never changed by it. Editing pressure waits for it.

### MIDI

MIDI is important to the owner: it gets deep research before it is designed, and it must work in the
browser version too, through Web MIDI **(decided)**.

- **MIDI out per sound** **(decided)**: every sound gets a MIDI channel item, Off by default, and its
  notes go out on that channel with their velocity, length and pressure while it still plays inside.
  The ENGINE item gains a third choice beside sample and synth, MIDI: a sound that only sends notes
  and uses no voice.
- **MIDI clock in and out** **(decided)**, with start and stop. Incoming clock pulses become ordinary
  input events (Foundation), so replays stay identical.
- Sending knob movements as MIDI controls can come with automation.

### Other

- **Typing names** for sounds and projects. The project file reserves room for them (Project model).
- **Richer screen graphics** (Look).
- **Remapping controls on the device itself:** a product question left open by the Foundation
  **(open)**.

## A later round

Not in version 2, kept for a possible later round **(decided)**:

- **Cropping a sample to its trim points.** On the EP-133 it cuts the file itself; here a file can be
  shared by several sounds, as chopped slices are, so cropping in place would break the others.
- **Performance effects:** the EP-133's punch-in effects (hold FX, each pad one effect on the whole
  mix, pressure sets its strength, several at once).
- **Quantizing notes after they were recorded:** the EP-133's timing correct (snap a pad's notes, or
  only those passing while a pad is held; shift them a tick at a time).

## Decided with the electronics (part 3)

- **Velocity curves.** The VELOCITY switch stays On or Off; the curves depend on the pad sensors, so
  they are designed with them **(decided)**.
- **Battery.** Replaceable AA or AAA cells with USB power, as on the EP-133, or a built-in
  rechargeable battery charged over USB, as on the OP-XY and the M8 **(decided)**. A stronger
  processor needs more power than AAA cells give. With either, the core gains a battery meter and a
  clean save and restart when the battery runs low.

## Not doing

- Workflow B's list: quantizing on playback, per-step parameter locks, pad mappings per pattern
  **(decided)**.
- **Lower recording rates** (the EP-133's lo, mid and hi) **(decided)**.
- **Analog clock sync sockets** (sync in and out on 3.5 mm) **(decided)**. Ableton Link was not taken
  up; it would need Wi-Fi on the device.

## What version 2 tells the electronics

From the EP-133 research; the EP-133's figures are Teenage Engineering's, the rest is reasoning to be
checked as each feature is built:

1. **Processing power,** the most limiting. Sound engines, stretching, layers, a filter type on every
   voice and the effects multiply the cost per voice; the worst-case scenes measure it as each
   feature lands (Foundation's budget). The EP-133 plays 16 mono or 12 stereo voices, fewer when
   stretched.
2. **Storage size and write speed.** Recording at 48 kHz, 16 bits in stereo writes 192 KB a second.
   The EP-133 has 128 MB of sample storage.
3. **Pads that measure pressure continuously,** not only how hard they are hit.
4. **The audio input:** a stereo line input (the EP-133's takes 0 to 12 dB of gain) and a microphone
   with its own preamp; a short delay from input to output for the live input.
5. **MIDI sockets** in and out, and **USB** that acts as a MIDI device and as a sound card.
6. **Power:** the battery choice and the processor's draw decide each other.

Sample memory is not expected to limit: version 1 assumes at least 64 MB (Foundation).

## Old saved projects

In version 1 a format change is a clean break: projects in an old format can only be deleted.
Converting them was planned with the companion, which now comes last. Version 2 keeps the clean
break for now; converting old projects as they open starts from a point the owner chooses, such as
when real music starts being kept in it **(decided)**. Until then, a milestone that changes the
format makes the saved projects deletable only.

## Research sources

- Teenage Engineering, [EP-133 K.O. II guide](https://teenage.engineering/guides/ep-133): functions,
  modes, play and record, effects, system, how-to, tech specs and the release notes up to OS 2.5;
  read on 2026-12-10.
