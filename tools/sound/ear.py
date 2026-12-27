#!/usr/bin/env python3
"""ear.py file...: what a sound-recognition model (YAMNet, 521 kinds of sound) takes each recording for. Free; a sanity check, not taste."""
import sys, os, csv, warnings, numpy as np; warnings.filterwarnings("ignore")
os.environ["TF_CPP_MIN_LOG_LEVEL"] = "3"
import librosa
from ai_edge_litert.interpreter import Interpreter
H = os.path.dirname(os.path.abspath(__file__))
names = [r[2] for r in list(csv.reader(open(H + "/yam/class_map.csv")))[1:]]
it = Interpreter(H + "/yam/yamnet.tflite"); it.allocate_tensors()
i0, o0 = it.get_input_details()[0], it.get_output_details()[0]; N = int(np.prod(i0["shape"]))
def hear(f):
    x, _ = librosa.load(f, sr=16000, mono=True); x = x / (np.abs(x).max() + 1e-9) * .8
    # short sounds sit at the front of a window of silence, as they would in life
    x = np.pad(x, (800, 800)); rows = []
    for s in range(0, max(1, len(x) - N // 2), N // 2):
        w = np.zeros(N, np.float32); seg = x[s:s + N]; w[:len(seg)] = seg
        it.set_tensor(i0["index"], w.reshape(i0["shape"])); it.invoke(); rows.append(it.get_tensor(o0["index"]).reshape(-1))
    p = np.max(rows, 0) if len(rows) < 6 else np.mean(rows, 0)
    k = np.argsort(-p)[:6]; return [(names[j], float(p[j])) for j in k]
if __name__ == "__main__":
    for f in sys.argv[1:]:
        print(os.path.basename(f)[:26], ", ".join(f"{n} {v:.2f}" for n, v in hear(f)))
