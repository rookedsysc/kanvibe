"""Run the real macOS application on an isolated QA fixture. Use the active OS input source."""
import json
import os
import shutil
import select
import subprocess
import sys
import tempfile
import time
from pathlib import Path

repo = Path.cwd()
sys.path[:0] = [str(repo / 'parity/fixtures'), str(repo / 'qa/mobile')]
from build_fixture import build_fixture
from desktop_fixture import ControlClient

tmp = Path(os.environ['RUNNER_TEMP'])
out = tmp / 'window-evidence'
work = Path(tempfile.mkdtemp(prefix='kv-mac-'))
binary = repo / 'target/debug/kanvibe'
bundle = work / 'KanVibe.app/Contents'
(bundle / 'MacOS').mkdir(parents=True)
shutil.copy2(binary, bundle / 'MacOS/kanvibe')
(bundle / 'Info.plist').write_text((repo/'packaging/macos/Info.plist.in').read_text().replace('@VERSION@','0.0.1'))
fixture = build_fixture(work / 'fixture', 'full', {'ui_language':'ko'})
env = dict(os.environ, HOME=fixture['home'], TMPDIR=str(work), PATH=fixture['bin']+os.pathsep+os.environ['PATH'])
for key in ['XDG_CONFIG_HOME','XDG_STATE_HOME','XDG_DATA_HOME','XDG_CACHE_HOME','TMUX_TMPDIR']:
    folder=work/key.lower();folder.mkdir(mode=0o700);env[key]=str(folder)
helper = str(tmp/'input')
def native(*args):
    return subprocess.check_output([helper,*map(str,args)],text=True,timeout=15).strip()
def wait_for(fn, message):
    until=time.monotonic()+30
    while time.monotonic()<until:
        value=fn()
        if value:return value
        time.sleep(.2)
    raise RuntimeError(message)
def write():
    (out/'gui-results.json').write_text(json.dumps(result,indent=2,ensure_ascii=False))
def tmux_panes():
    result = subprocess.run(['tmux','list-panes','-a','-F','#{session_id} #{window_id} #{pane_id}'],env=env,text=True,capture_output=True,timeout=6)
    return sorted(result.stdout.splitlines())
def snap(name,window):
    p=subprocess.run(['screencapture','-x','-l',str(window),str(out/(name+'.png'))],capture_output=True,timeout=10)
    return p.returncode == 0 and (out/(name+'.png')).is_file()
def menu_probe(pid):
    if 'accessibility=true' not in result['permissions']:
        return {'status':'Accessibility unavailable'}
    script = 'tell application "System Events"\n set p to first application process whose unix id is '+str(pid)+'\n tell menu item "Close Window" of menu "Window" of menu bar item "Window" of menu bar 1 of p\n return {value of attribute "AXMenuItemCmdChar", value of attribute "AXMenuItemCmdModifiers"}\n end tell\nend tell'
    try:
        return {'status':'inspected','value':subprocess.check_output(['osascript','-e',script],text=True,timeout=8).strip()}
    except (subprocess.SubprocessError,OSError):
        return {'status':'menu attribute unavailable'}
initial_source=native('source')
result={'originalInputSource':initial_source,'permissions':native('permissions'),'tests':[]}
write()
if 'eventPosting=true' not in result['permissions']:
    raise SystemExit('macOS did not grant key-post access on this hosted desktop.')
sources=[('origin',initial_source),('korean','com.apple.inputmethod.Korean.2SetKorean')]
targets={'board':('/ko',{'selector':"[data-kanban-task-card='true'][data-kanban-status='todo']"}),
         'terminal':('/ko/task/22222222-2222-4222-8222-000000000010',{'selector':'.xterm-screen'})}
try:
    for source_name,identifier in sources:
        if source_name!='origin':
            try:native('select-source',identifier)
            except subprocess.CalledProcessError:
                result['tests'].append({'source':identifier,'status':'input source unavailable'});write();continue
        for name,(route,target) in targets.items():
            item={'route':name,'source':native('source'),'status':'started'}
            result['tests'].append(item);write()
            sock=work/(source_name+'-'+name+'.sock')
            with (work/'app.log').open('a') as log:
                proc=subprocess.Popen([str(bundle/'MacOS/kanvibe'),'--qa-harness','--platform','mac','--data-dir',fixture['appdata'],'--fixture-root',fixture['root'],'--control-socket',str(sock),'--fixed-now','2026-01-15T03:00:00Z','--window-size','1050x700','--route',route],env=env,stdout=log,stderr=log)
                try:
                    wait_for(sock.exists,'app control unavailable')
                    ctl=ControlClient(sock)
                    ctl.send({'cmd':'wait_for','target':target,'timeout_ms':30000})
                    ctl.send({'cmd':'wait_idle'})
                    native('activate',proc.pid)
                    def windows():return native('list',proc.pid).split()
                    one=wait_for(windows,'no real macOS app window')
                    assert len(one)==1,one
                    time.sleep(.3)
                    item['activeInputSource']=native('source')
                    if source_name=='korean' and item['activeInputSource']!=identifier:
                        native('select-source',identifier)
                        item['activeInputSource']=native('source')
                        if item['activeInputSource']!=identifier:raise RuntimeError('input source changed after app activation')
                    item['windowMenu']=menu_probe(proc.pid)
                    if name=='board' and item['windowMenu']['status']=='inspected':
                        probe='tell application "System Events" to click menu bar item "Window" of menu bar 1 of (first application process whose unix id is '+str(proc.pid)+')'
                        subprocess.run(['osascript','-e',probe],capture_output=True,timeout=8)
                        time.sleep(.25)
                        shot=subprocess.run(['screencapture','-x','-R0,0,900,480',str(out/(source_name+'-window-menu.png'))],timeout=10)
                        item['menuScreenCapture']=shot.returncode==0
                        subprocess.run(['osascript','-e','tell application "System Events" to key code 53'],capture_output=True,timeout=8)
                    if name=='board':
                        native('key',45) # macOS ANSI N with Cmd+Shift
                        two=wait_for(lambda:windows() if len(windows())==2 else None,'second window did not open')
                        child=next(w for w in two if w not in one)
                        item['secondWindowCapture']=snap(source_name+'-two-windows-focused',child)
                        native('key',13)
                        wait_for(lambda:windows()==one,'focused close did not preserve original window')
                        item['multiWindowStatus']='preserved original window'
                        native('activate',proc.pid)
                    if name=='terminal':
                        ctl.send({'cmd':'click','target':target})
                    before=tmux_panes()
                    if name=='terminal' and not before:raise RuntimeError('fixture terminal has no tmux pane')
                    item['beforeWindowIDs']=one
                    item['beforeCapture']=snap(source_name+'-'+name+'-before',one[0])
                    native('key',13) # macOS ANSI W with Cmd+Shift
                    wait_for(lambda:proc.poll() is not None or not windows(),'window did not close')
                    item['afterWindowIDs']=windows() if proc.poll() is None else []
                    item['terminalPanesPreserved']=before==tmux_panes()
                    if name=='terminal':assert item['terminalPanesPreserved']
                    item['status']='closed';write()
                except Exception as error:
                    item['status']=str(error);write()
                finally:
                    if proc.poll() is None:
                        proc.terminate()
                        try:proc.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            proc.kill();proc.wait(timeout=5)
finally:
    if native('source')!=initial_source:
        subprocess.run([helper,'select-source',initial_source],check=False,timeout=5)
    write()

def check_rebinding():
    case = result['returnBinding'] = {'status': 'starting'}
    custom = build_fixture(work/'rebound', 'full', {
        'ui_language': 'ko',
        'shortcut_bindings': json.dumps({'terminalWindowClose': 'Mod+Alt+Enter'}),
    })
    socket = work/'rekey.sock'
    args = [str(bundle/'MacOS/kanvibe'), '--qa-harness', '--platform', 'mac',
            '--data-dir', custom['appdata'], '--fixture-root', custom['root'],
            '--control-socket', str(socket), '--fixed-now', '2026-01-15T03:00:00Z',
            '--window-size', '1050x700', '--route', '/ko/settings/shortcuts']
    custom_env=dict(env, HOME=custom['home'], PATH=custom['bin']+os.pathsep+os.environ['PATH'])
    with (work/'rebind.log').open('w') as log, subprocess.Popen(args, env=custom_env, stdout=log, stderr=log) as app:
        probe = None
        try:
            def ready():
                if app.poll() is not None:
                    raise RuntimeError('rebind app exited before opening socket: '+(work/'rebind.log').read_text()[-500:])
                return socket.exists()
            wait_for(ready, 'shortcut settings did not start')
            control = ControlClient(socket)
            record = {'role':'button', 'name':'녹화', 'exact':True, 'nth':0}
            control.send({'cmd':'wait_for','target':record,'timeout_ms':20000})
            control.send({'cmd':'wait_idle'})
            native('activate',app.pid)
            def windows():return native('list',app.pid).split()
            one = wait_for(windows,'missing settings window')
            assert len(one) == 1,one
            probe = subprocess.Popen([helper, 'watch-menu', str(app.pid)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
            def read_item():
                probe.stdin.write('read\n');probe.stdin.flush()
                if not select.select([probe.stdout],[],[],5)[0]: raise RuntimeError('menu watcher timed out')
                return json.loads(probe.stdout.readline())
            def checkpoint(name, predicate):
                def measured():
                    value=read_item()
                    case[name]=value
                    write()
                    return value if predicate(value) else None
                return wait_for(measured, name+' incorrect menu state: '+str(case.get(name)))
            def is_return(value):
                return value['sameItem'] and value['modifiers']==2 and (value['codes']==[13] or value['glyph'] in (36,37))
            checkpoint('initial',is_return)
            control.send({'cmd':'click','target':record})
            control.send({'cmd':'wait_idle'})
            checkpoint('recording',lambda value: value['sameItem'] and not value['codes'] and value['glyph'] in (-1,0))
            case['recordingCapture']=snap('rebound-recording',one[0])
            native('key',53,'none')
            checkpoint('restored',is_return)
            native('key',45)
            two=wait_for(lambda:windows() if len(windows())==2 else None,'second window did not open')
            case['beforeWindowIDs']=two
            case['beforeCapture']=snap('rebound-before',next(win for win in two if win not in one))
            native('key',36,'command-option')
            wait_for(lambda:windows()==one,'Cmd+Option+Return did not preserve the original window')
            case['afterWindowIDs']=windows()
            case['afterCapture']=snap('rebound-after',one[0])
            case['status']='passed'
        finally:
            if probe is not None:
                probe.stdin.close()
                try:probe.wait(timeout=5)
                except subprocess.TimeoutExpired:probe.kill();probe.wait()
            app.terminate()
            write()

try:check_rebinding()
except Exception as e:
    result['returnBinding']['status']=str(e)
    write()
if not all(t['status']=='closed' for t in result['tests']) or result['returnBinding']['status']!='passed':sys.exit(1)
