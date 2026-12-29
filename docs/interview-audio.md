# Interview audio

Open a case with sound on. Wait for “Audio ready offline” before you disconnect.
Keep the tab open. You can replay each line or switch the voice off. The caption stays on screen.

The interviewer reacts to your questions, the phase and the clock. The browser does not analyze your speech.
Only “Record answer” requests microphone access. Recording stops when you hide the tab.
Use “Your answer” to listen and “Download” to save a copy before you finish.
Finishing or discarding the round, reloading or leaving the page clears the recordings.
A copy you downloaded stays on your device.

## Check a change

Run these commands from the repository root with Node, FFmpeg and ffprobe.
The first command prints the character count and estimated speech cost for all clips and for missing clips.
Check the rate and remaining project credit before you generate audio. The project limit is $40, including transcription.

```sh
node tools/interview-audio.mjs
node tools/interview-audio.mjs --case checkpoint-storage-system --list
acct cogore-voice node tools/interview-audio.mjs --case checkpoint-storage-system --generate
acct cogore-voice node tools/interview-audio.mjs --case checkpoint-storage-system --transcribe
```

Compare the transcript with the script. Check numbers, units and names.
For example, 100 Gbit/s and 12.5 GB/s use different units.
Change the spoken form in `packages/study/src/interview/speech.ts` if necessary.
To check one line again, add `--line open` to the transcription command.
Transcription reads local clips from `.local/interview-voice`. It never reads a learner's recording.

## Publish the clips

```sh
acct cogore-voice node tools/interview-audio.mjs --generate
node tools/interview-audio.mjs --check
acct cloudflare node tools/interview-audio.mjs --upload
node tools/interview-audio.mjs --verify --part 1
```

Each batch stops after a time limit. If `left` is positive, repeat the command.
If a request fails, check the line ID and the error before you retry.
For verification, run each part through the printed part count. Each part checks up to 150 files.
Verification checks the public response, media type, cache policy and cross-origin access.

OpenRouter supplies speech from `elevenlabs/eleven-v4` and transcripts from `elevenlabs/scribe-v2`.
FFmpeg targets −18 LUFS and encodes mono Opus at 32 kbit/s in WebM.
The file name is the SHA-256 hash of the voice, spoken text and settings.
The R2 bucket `cogore-public` serves each file at `https://cdn.cogore.com/voice/<hash>.webm`.
The files have a one-year immutable cache policy. Keep older files available for saved pages.

Track `apps/web/src/features/interview/voice.json` in Git. Keep the audio and upload receipts in the local folder.
Each line ID maps to a hash, duration and caption interval in milliseconds.
One caption covers one complete clip. The browser stores only public clips in the `cogore-interview-voice` cache.
