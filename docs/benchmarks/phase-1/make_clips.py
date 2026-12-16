"""Builds the phase-1 benchmark clips.

Synthesises the texts in texts.py with Piper voices through sherpa-onnx
(phonemes from espeak-ng) and writes <name>.wav + <name>.txt (reference)
into OUT. See docs/benchmarks/phase-1.md.

Usage: python3 make_clips.py TTS_DIR OUT
"""
import glob, json, os, re, subprocess, sys, wave
import numpy as np, sherpa_onnx
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from texts import TEXTS
TTS_DIR, OUT = sys.argv[1], sys.argv[2]


def phonemize(text, voice):
    # Piper keeps clause punctuation in the phoneme string; espeak-ng's CLI
    # drops it, so phonemize clause by clause and put it back.
    out = []
    for chunk, punct in re.findall(r"([^.,;:?!¿¡]+)([.,;:?!]?)", text):
        chunk = chunk.strip()
        if not chunk:
            continue
        ipa = subprocess.run(["espeak-ng", "-q", "--ipa", "-v", voice, chunk],
                             capture_output=True, text=True, check=True).stdout
        out.append(" ".join(ipa.split()) + punct)
    return " ".join(out)

cache = {}
for name, (voice, text) in TEXTS.items():
    d = f"{TTS_DIR}/{voice}"
    meta = json.load(open(glob.glob(f"{d}/*.onnx.json")[0]))
    if voice not in cache:
        model = glob.glob(f"{d}/*.onnx")[0]
        cfg = sherpa_onnx.OfflineTtsConfig(model=sherpa_onnx.OfflineTtsModelConfig(
            vits=sherpa_onnx.OfflineTtsVitsModelConfig(model=model, tokens=f"{d}/tokens.txt", data_dir=f"{d}/espeak-ng-data"),
            num_threads=4))
        cache[voice] = sherpa_onnx.OfflineTts(cfg)
    gen = sherpa_onnx.GenerationConfig()
    gen.sid = 0
    gen.speed = 1.0
    sentences = re.findall(r"[^.?!]+[.?!]?", text)
    gen.phoneme_codepoints = [[ord(c) for c in phonemize(s.strip(), meta["espeak"]["voice"])]
                              for s in sentences if s.strip()]
    audio = cache[voice].generate(text, gen)
    samples = np.array(audio.samples, dtype=np.float32)
    pcm = (np.clip(samples, -1, 1) * 32767).astype(np.int16)
    with wave.open(f"{OUT}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(audio.sample_rate); w.writeframes(pcm.tobytes())
    open(f"{OUT}/{name}.txt", "w").write(text)
    print(name, round(len(samples) / audio.sample_rate, 1), "s")
