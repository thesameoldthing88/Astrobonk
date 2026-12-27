"""the game's own test for whether two sounds can be told apart (src/ears.rs `image`, `apart`), in python"""
import numpy as np
from scipy import signal
SR=44100
def image(x, steps=50):
    m=x.mean(0)[:int(.01*SR)*steps]; out=[]; fc=80.0; w=int(.01*SR)
    m=np.concatenate([m,np.zeros(w*steps-len(m))])
    while fc<12000:
        w0=2*np.pi*fc/SR; al=np.sin(w0)/(2*4.0); b=np.array([al,0,-al])/(1+al); a=np.array([1,-2*np.cos(w0)/(1+al),(1-al)/(1+al)])
        y=signal.lfilter(b,a,signal.lfilter(b,a,m)); out.append((y*y).reshape(steps,w).sum(1)); fc*=1.26
    o=np.array(out); return np.maximum(10*np.log10(o/o.max()+1e-12),-45)
def apart(a,b):
    k=np.maximum(a,b)>-40; return float(np.abs(a-b)[k].mean())

if __name__ == "__main__":
    # venv/bin/python tools/apart.py hit kill crit hurt : how far every pair is apart at its closest, in decibels
    import sys, os, glob; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from kit import load, OUT
    S = {n: [image(load(f)) for f in sorted(glob.glob(f"{OUT}/{n}_*.wav"))] for n in sys.argv[1:]}
    for n, t in S.items(): print(f"{n}: {len(t)} takes, two of them at most {max([apart(a, b) for a, b in zip(t[:-1], t[1:])] or [0]):.1f} dB apart")
    N = list(S)
    for i, a in enumerate(N):
        for b in N[i + 1:]: print(f"{a} and {b}: {min(apart(p, q) for p in S[a] for q in S[b]):.1f} dB apart at the closest")
