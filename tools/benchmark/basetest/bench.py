"""Run stock Electron Mimi and record Linux process-tree memory in KiB."""
import json, os, statistics, subprocess, sys, time
from pathlib import Path
def descendants(pid):
    ps = subprocess.check_output(['ps','-C','electron','-o','pid=,ppid='],text=True)
    children={}
    for line in ps.splitlines():
        child,parent=map(int,line.split())
        children.setdefault(parent,[]).append(child)
    stack=[pid]
    while stack:
        current=stack.pop()
        yield Path('/proc')/str(current)
        stack.extend(children.get(current,[]))

def sample(pid):
    rows=[]
    for d in descendants(pid):
        try:
            name=(d/'comm').read_text().strip()
            if name in ('sh', 'python3','bash','dash'): continue # external ALSA sink
            metrics = dict((s.split(':')[0],int(s.split()[1])) for s in (d/'smaps_rollup').read_text().splitlines()[1:] if ':' in s)
            rows.append(dict(pid=int(d.name),name=name,private=metrics['Private_Clean']+metrics['Private_Dirty'],pss=metrics['Pss'],rss=metrics['Rss']))
        except FileNotFoundError:
            continue
    assert len(rows)>=5, rows
    return rows

def record(pid, label):
    result=[]
    t=time.monotonic()
    for i in range(10):
        time.sleep(max(0,t+i-time.monotonic()))
        rows=sample(pid)
        sums={k:sum(r[k] for r in rows) for k in ('private','rss','pss')}
        print(label,i+1,len(rows),sums,flush=True)
        result.append({'time':time.monotonic()-t,'processes':rows,**sums})
    print('Median MiB', {k:statistics.median(r[k] for r in result)/1024 for k in sums},flush=True)
    Path(label+'.json').write_text(json.dumps(result,indent=2)+'\n')

if __name__ == '__main__':
    cmd = [os.getenv('ELECTRON','linux/electron'),'--ozone-platform=x11','--disable-gpu','--alsa-output-device=default', *sys.argv[1:], 'baseline.cjs']
    p=subprocess.Popen(cmd,stdout=subprocess.PIPE,text=True)
    try:
        for line in p.stdout:
            print(line.strip(),flush=True)
            if line.startswith('SAMPLE '): record(p.pid,line.split()[1])
        sys.exit(p.wait())
    finally:
        if p.poll() is None: p.terminate()
