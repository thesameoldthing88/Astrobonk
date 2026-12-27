# booth.py out.mp4 take...   A listening booth: a woman says the number, then the take, twice. At most 12 takes.
# take = file or file@start-end (seconds; either may be left out: a.mp3@1.9- ). MAXS=6 longest seconds of each, TWICE=1.
import sys, os, subprocess, numpy as np, soundfile as sf, librosa
SR=44100; MAXS=float(os.environ.get('MAXS','6')); TWICE=os.environ.get('TWICE','1')=='1'
def load(f):
    a,b=0.0,None
    if '@' in f:
        f,c=f.split('@'); p=c.split('-'); a=float(p[0] or 0); b=float(p[1]) if len(p)>1 and p[1] else None
    y,_=librosa.load(f,sr=SR,mono=False); y=np.stack([y,y]) if y.ndim==1 else y[:2]
    return y[:,int(a*SR):None if b is None else int(b*SR)]
n=load('/workspace/in/numbers.mp3').mean(0)
CUT=[(.90,1.56),(2.40,2.96),(3.78,4.37),(5.30,5.88),(6.68,7.26),(7.96,8.76),(9.32,10.02),(10.6,11.15),(11.75,12.52),(12.98,13.58),(14.15,14.9),(15.3,15.95)]
words=[n[int(a*SR):int(b*SR)] for a,b in CUT]
out=[];marks=[];T=0
def add(x):
    global T
    out.append(x); T+=x.shape[1]/SR
gap=lambda s: add(np.zeros((2,int(s*SR))))
for i,f in enumerate(sys.argv[2:14]):
    y=load(f)[:,:int(MAXS*SR)]; p=np.abs(y).max(); y=y/p*.7 if p>1e-5 else y
    k=min(256,y.shape[1]); y=y.copy(); y[:,-k:]*=np.linspace(1,0,k)
    a=T; w=words[i]/np.abs(words[i]).max()*.35; add(np.stack([w,w])); gap(.35); add(y); gap(.45)
    if TWICE: add(y); gap(.45)
    gap(.35); marks.append((a,T,i+1))
x=np.concatenate(out,1); sf.write('/tmp/b.wav',x.T,SR)
flt=','.join(f"drawtext=text='{n}':fontsize=160:fontcolor=white:x=(w-tw)/2:y=(h-th)/2:enable='between(t,{a:.2f},{b:.2f})'" for a,b,n in marks)
subprocess.run(['ffmpeg','-v','error','-y','-f','lavfi','-i',f'color=c=navy:s=320x180:r=4:d={T:.2f}','-i','/tmp/b.wav','-vf',flt,'-c:v','libx264','-preset','veryfast','-pix_fmt','yuv420p','-c:a','aac','-b:a','192k','-shortest',sys.argv[1]],check=True)
print('booth',round(T,1),'s;',', '.join(f"{n}@{a:.1f}" for a,b,n in marks))
