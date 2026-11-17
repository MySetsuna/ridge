// Actual production handlers and transports; instrumentation only delays real replies.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { expect } from '@playwright/test';

const evidenceDir = resolve(process.env.RIDGE_WORKSPACE_NAVIGATION_EVIDENCE_DIR ?? 'artifacts/chg138/navigation');
await mkdir(evidenceDir, { recursive: true });
process.env.RIDGE_CWD_EVIDENCE_DIR = evidenceDir;
const config = join(evidenceDir, 'workspace-navigation.vite.config.mjs');
const instrument = name => `
globalThis.__ridgeWorkspaceProbe ??= { calls: [], hold: null };
for (const method of ['createWorkspace','openWorkspaceFromFile','switchWorkspace','closeWorkspace','closePane']) {
  const original = ${name}.prototype[method];
  ${name}.prototype[method] = async function(...args) {
    const probe = globalThis.__ridgeWorkspaceProbe;
    const held = probe.hold === method;
    const row = { method, args, stage: 'started' }; probe.calls.push(row);
    let value, error;
    try { value = await original.apply(this,args); } catch(caught) { error = caught; }
    Object.assign(row,{value,error:error?String(error.message??error):null,stage:'completed'});
    if(held) await new Promise(done=>{probe.release=()=>{probe.hold=null;done();};});
    if(error) throw error;
    return value;
  };
}`;
const treeHooks = `
globalThis.__ridgeWorkspaceProbe ??= { calls: [], hold: null };
globalThis.__ridgeWorkspaceProbe.tree = { newWorkspace, openSavedFile, switchWorkspace, selectPaneInWorkspace,
  closeWorkspace: id => closeWorkspace({stopPropagation(){}},id),
  closePane: id => closePaneRow({stopPropagation(){}},id),
  state: () => ({busy,err,savedErr,activeWorkspaceId,activePaneId}) };
</script>`;
await writeFile(config, `import base from ${JSON.stringify(pathToFileURL(resolve('vite.remote.config.js')).href)};
export default {...base,plugins:[{name:'owned-workspace-receipt-delay',enforce:'pre',transform(code,id){
 const file=id.split('?')[0].replaceAll('\\\\','/');
 if(file.endsWith('/transport/wsRemote.ts'))return code+${JSON.stringify(instrument('RemoteConnection'))};
 if(file.endsWith('/lib/cloudRemote.ts'))return code+${JSON.stringify(instrument('CloudRemoteConnection'))};
 if(file.endsWith('/lib/WorkspaceTree.svelte'))return code.replace('</script>',${JSON.stringify(treeHooks)});
 if(file.endsWith('/remote/MainApp.svelte'))return code.replace('</script>',${JSON.stringify("globalThis.__ridgeWorkspaceProbe ??= {calls:[],hold:null}; globalThis.__ridgeWorkspaceProbe.ui=ui; globalThis.__ridgeWorkspaceProbe.getLink=()=>ws;\n</script>")});
 if(file.endsWith('/remote/App.svelte'))return code.replaceAll('<MainAppComp {ws} />','{#if !probeUnmounted}<MainAppComp {ws} />{/if}').replace('</script>',${JSON.stringify("let probeUnmounted=$state(false);globalThis.__ridgeWorkspaceProbe ??= {calls:[],hold:null};globalThis.__ridgeWorkspaceProbe.unmount=()=>{probeUnmounted=true;};globalThis.__ridgeWorkspaceProbe.replaceAdapter=()=>{const prior=ws;ws=new Proxy(prior,{get(target,key){const value=Reflect.get(target,key,target);return typeof value==='function'?value.bind(target):value;}});};\n</script>")});
}},...base.plugins]};
`);
process.env.RIDGE_CWD_PROBE_VITE_CONFIG = config;
const { lan, cloud } = await import('./remote-cwd-acceptance.mjs');
const reports = [];
async function scenario({ page, root, workspaceId, panes, command, request, transport, evidence }) {
  const report = { transport, checks: [], status: 'RUNNING' };
  reports.push(report);
  try {
  evidence.scope = 'Production components and real Kernel/PTYs; test-only real-reply delay and navigation hooks. LAN HTTPS/TOTP/WSS; Cloud loopback account/signaling and actual WebRTC/E2EE. Not WAN, physical-phone or native-survival evidence.';
  await page.waitForFunction(() => globalThis.__ridgeWorkspaceProbe?.tree);
  await command('set_user_default_cwd', { path: root });
  const rows = async () => { const v = await request('GET', '/v1/domain/ptys'); return Array.isArray(v) ? v : v.ptys; };
  const originals = (await rows()).map(p => ({ id: p.id ?? p.pty_id, pid: p.pid ?? p.child_pid }));
  assert.ok(originals.every(p => p.id && Number.isInteger(p.pid)));
  const select = async (workspace = workspaceId, pane = panes[0]) => {
    await page.evaluate(async ({ workspace, pane }) => {
      const p = globalThis.__ridgeWorkspaceProbe;
      if (p.getLink().state() !== 'connected') throw Error('Transport not connected');
      if (!await p.getLink().switchWorkspace(workspace)) throw Error('Workspace switch rejected');
      p.ui.navigate(workspace, pane);
    }, { workspace, pane });
    await page.waitForTimeout(100);
  };
  const finish = async () => {
    await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.release());
    await expect.poll(() => page.evaluate(() => globalThis.__ridgeWorkspaceProbe.tree.state().busy)).toBe(false);
    await page.waitForTimeout(150);
  };
  const assertOriginals = async () => {
    const current = await rows();
    for (const original of originals) {
      const live = current.find(p => (p.id ?? p.pty_id) === original.id);
      assert.ok(live, 'original terminal preserved');
      assert.equal(live.pid ?? live.child_pid, original.pid, 'original process preserved');
    }
  };
  for (const phase of ['createWorkspace', 'switchWorkspace']) {
    for (const navigation of ['none', 'pane', 'same-pane', 'A-B-A', 'replace']) {
      await select();
      const before = await rows();
      const visibleCreate = phase === 'createWorkspace' && navigation === 'none';
      const start = await page.evaluate(({phase,visibleCreate}) => {
        const p = globalThis.__ridgeWorkspaceProbe;
        p.hold = phase;
        const start = p.calls.length;
        if (!visibleCreate) { void p.tree.newWorkspace(); void p.tree.newWorkspace(); }
        return start;
      }, {phase,visibleCreate});
      if (visibleCreate) {
        if (!await page.locator('.tree-head-actions').isVisible()) await page.locator('button.tree-trigger').tap();
        const button = page.locator('.tree-head-actions .tree-add').last();
        await button.tap();
        await button.dispatchEvent('click');
      }
      await page.waitForFunction(({start,phase}) => globalThis.__ridgeWorkspaceProbe.calls.slice(start).some(r => r.method === phase && r.stage === 'completed'), {start,phase});
      const created = await page.evaluate(start => globalThis.__ridgeWorkspaceProbe.calls.slice(start).find(r => r.method === 'createWorkspace'), start);
      assert.equal(created.error, null);
      assert.ok(created.value, 'actual workspace created');
      const topology = await request('GET', '/v1/domain/workspaces/' + created.value);
      assert.equal(topology.panes.length, 1, 'host default pane reused');
      const callsBeforeRelease = await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.calls.length);
      await page.evaluate(({navigation,workspaceId,first,second}) => {
        const p = globalThis.__ridgeWorkspaceProbe;
        if (navigation === 'pane') p.ui.select(workspaceId,second);
        if (navigation === 'same-pane') p.ui.select(workspaceId,first);
        if (navigation === 'A-B-A') { p.ui.select(workspaceId,second); p.ui.select(workspaceId,first); }
        if (navigation === 'replace') p.replaceAdapter();
      }, {navigation,workspaceId,first:panes[0],second:panes[1]});
      await finish();
      const expected = navigation === 'none' ? created.value : workspaceId;
      assert.equal(await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.ui.activeWorkspaceId), expected, `${phase}/${navigation}: late result did not override selection`);
      if (navigation !== 'none') {
        assert.equal(await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.ui.activePaneId), navigation === 'pane' ? panes[1] : panes[0]);
        assert.equal(await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.calls.length), callsBeforeRelease, 'late result sent no follow-up mutation');
      }
      const state = await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.tree.state());
      assert.equal(state.err, '');
      const calls = await page.evaluate(start => globalThis.__ridgeWorkspaceProbe.calls.slice(start), start);
      assert.equal(calls.filter(r => r.method === 'createWorkspace').length, 1, 'duplicate activation submitted once');
      assert.equal((await rows()).length, before.length + 1, 'one default PTY, no duplicate creation');
      await assertOriginals();
      report.checks.push({operation:'create',phase,navigation,workspaceId:created.value,defaultPane:topology.panes[0],singleCreate:true,visibleButton:visibleCreate});
    }
  }
  const targetWorkspace = (await request('POST','/v1/domain/workspaces',{name:'Workspace operation target'})).workspace_id;
  const targetPane = (await request('GET','/v1/domain/workspaces/'+targetWorkspace)).panes[0];
  const saved = await request('POST','/v1/domain/workspace-files',{operation:'save',workspaceId:targetWorkspace,name:'Navigation fixture'});
  assert.equal(saved.ok,true,JSON.stringify(saved));
  const savedPath = saved.value.path;
  assert.ok(savedPath.endsWith('.ridge'), 'actual saved workspace file');
  const begin = async (operation, method, argument) => {
    return page.evaluate(({operation,method,argument}) => {
      const p=globalThis.__ridgeWorkspaceProbe;
      const start=p.calls.length;
      p.hold=method;
      if(operation==='selectPaneInWorkspace') void p.tree[operation](argument.workspace,argument.pane);
      else void p.tree[operation](argument);
      return start;
    }, {operation,method,argument});
  };
  const receipt = async (start,method) => {
    await page.waitForFunction(({start,method})=>globalThis.__ridgeWorkspaceProbe.calls.slice(start).some(r=>r.method===method&&r.stage==='completed'),{start,method});
    return page.evaluate(({start,method})=>globalThis.__ridgeWorkspaceProbe.calls.slice(start).find(r=>r.method===method),{start,method});
  };
  for(const operation of ['openSavedFile','switchWorkspace','selectPaneInWorkspace','closeWorkspace']) {
    const phases=operation==='openSavedFile'?['openWorkspaceFromFile','switchWorkspace']:[operation==='selectPaneInWorkspace'?'switchWorkspace':operation];
    for(const phase of phases) for(const navigation of ['none','pane','same-pane','A-B-A','replace']) {
      await select();
      const closing=operation==='closeWorkspace'?(await request('POST','/v1/domain/workspaces',{name:'Private close fixture'})).workspace_id:null;
      const argument=operation==='openSavedFile'?savedPath:operation==='selectPaneInWorkspace'?{workspace:targetWorkspace,pane:targetPane}:closing??targetWorkspace;
      let start;
      const visibleOpen=operation==='openSavedFile'&&phase==='openWorkspaceFromFile'&&navigation==='none';
      if(visibleOpen){
        if(!await page.locator('.tree-head-actions').isVisible())await page.locator('button.tree-trigger').tap();
        await page.locator('.tree-head-actions .tree-add').first().tap();
        await expect(page.locator('.saved-row').filter({hasText:'Navigation fixture'}).first()).toBeVisible();
        start=await page.evaluate(phase=>{const p=globalThis.__ridgeWorkspaceProbe;p.hold=phase;return p.calls.length;},phase);
        await page.locator('.saved-row').filter({hasText:'Navigation fixture'}).first().tap();
      }else start=await begin(operation,phase,argument);
      const real=await receipt(start,phase);
      assert.equal(real.error,null, `${operation}: actual host operation succeeded`);
      assert.ok(real.value, `${operation}: real host receipt`);
      await page.evaluate(({navigation,workspaceId,first,second})=>{
        const p=globalThis.__ridgeWorkspaceProbe;
        if(navigation==='pane')p.ui.select(workspaceId,second);
        if(navigation==='same-pane')p.ui.select(workspaceId,first);
        if(navigation==='A-B-A'){p.ui.select(workspaceId,second);p.ui.select(workspaceId,first);}
        if(navigation==='replace')p.replaceAdapter();
      },{navigation,workspaceId,first:panes[0],second:panes[1]});
      await finish();
      const expected=navigation==='none'&&operation!=='closeWorkspace'?(operation==='openSavedFile'?(await page.evaluate(start=>globalThis.__ridgeWorkspaceProbe.calls.slice(start).find(r=>r.method==='openWorkspaceFromFile').value,start)):targetWorkspace):workspaceId;
      assert.equal(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activeWorkspaceId),expected,`${operation}/${phase}/${navigation}: expected workspace`);
      if(navigation!=='none')assert.equal(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activePaneId),navigation==='pane'?panes[1]:panes[0]);
      const state=await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.tree.state());
      assert.equal(state.err,'');assert.equal(state.savedErr,'');
      if(closing){const list=await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.getLink().listWorkspaces());assert.ok(!list.workspaces.some(w=>w.id===closing),'closed test workspace stays removed');}
      await assertOriginals();
      report.checks.push({operation,phase,navigation,realReceipt:true,visibleButton:visibleOpen});
    }
  }
  for(const navigation of ['none','pane','replace']) {
    await select();
    const start=await begin('openSavedFile','openWorkspaceFromFile',join(root,'nonexistent-navigation-fixture.ridge'));
    const real=await receipt(start,'openWorkspaceFromFile');
    assert.ok(real.error||!real.value,'real missing-file rejection');
    if(navigation!=='none')await page.evaluate(({navigation,workspaceId,pane})=>{const p=globalThis.__ridgeWorkspaceProbe;p.ui.select(workspaceId,pane);if(navigation==='replace')p.replaceAdapter();},{navigation,workspaceId,pane:panes[1]});
    await finish();
    const state=await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.tree.state());
    if(navigation==='none')assert.ok(state.savedErr,'current business failure visible');
    else assert.equal(state.savedErr,'','stale business failure hidden');
    report.checks.push({operation:'openSavedFile',navigation,kind:'real-business-rejection'});
  }
  for(const navigation of ['none','pane','replace']) {
    const privateWorkspace=(await request('POST','/v1/domain/workspaces',{name:'Private pane close fixture'})).workspace_id;
    const closing=(await request('GET','/v1/domain/workspaces/'+privateWorkspace)).panes[0];
    const started=await request('POST','/v1/domain/ptys',{pty_id:closing,workspace_id:privateWorkspace,program:'cmd.exe',args:['/d','/q','/k'],cwd:root,env:{},role:'shell',cols:80,rows:24});
    assert.equal(started.ok,true,'private closing terminal started');
    const remaining=await page.evaluate(workspace=>globalThis.__ridgeWorkspaceProbe.getLink().createPane(undefined,workspace),privateWorkspace);
    assert.ok(remaining,'actual second terminal created');
    await select(privateWorkspace,closing);
    const start=await begin('closePane','closePane',closing);
    const real=await receipt(start,'closePane');
    assert.equal(real.value,true,'actual close succeeded');
    assert.deepEqual(real.args[0],{workspaceId:privateWorkspace,paneId:closing},'complete original PaneRef');
    if(navigation!=='none')await page.evaluate(({navigation,workspaceId,pane})=>{const p=globalThis.__ridgeWorkspaceProbe;p.ui.select(workspaceId,pane);if(navigation==='replace')p.replaceAdapter();},{navigation,workspaceId,pane:panes[0]});
    await finish();
    assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activePaneRef()),navigation==='none'?{workspaceId:privateWorkspace,paneId:remaining}:{workspaceId,paneId:panes[0]});
    const topology=await request('GET','/v1/domain/workspaces/'+privateWorkspace);
    assert.ok(!topology.panes.includes(closing)&&topology.panes.includes(remaining));
    await assertOriginals();
    report.checks.push({operation:'closePane',navigation,originalPaneRef:true,originalProcessesPreserved:true});
  }
  await select();
  const reconnectStart=await begin('newWorkspace','createWorkspace');
  const reconnectReceipt=await receipt(reconnectStart,'createWorkspace');
  assert.ok(reconnectReceipt.value);
  await page.evaluate(transport=>{
    const p=globalThis.__ridgeWorkspaceProbe;p.states=[];p.oldLink=p.getLink();p.oldUi=p.ui;
    p.stopState=p.getLink().onStateChange(state=>p.states.push(state));
    if(transport==='lan'){
      const socket=globalThis.__ridgeWorkspaceSockets.findLast(socket=>socket.readyState===1&&new URL(socket.url).pathname==='/ws');
      if(!socket)throw Error('Missing actual LAN WebSocket');socket.close(3001,'Owned reconnect acceptance');
    }else{
      const peer=globalThis.__ridgeWorkspacePeers.findLast(peer=>peer.connectionState==='connected');
      if(!peer)throw Error('Missing actual Cloud peer');peer.close();
    }
  },transport);
  await page.waitForFunction(()=>{const p=globalThis.__ridgeWorkspaceProbe;return p.states.some(s=>s!=='connected')&&p.getLink().state()==='connected';},undefined,{timeout:30000});
  await page.waitForTimeout(200);
  const afterReconnect=await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activePaneRef());
  await finish();
  assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activePaneRef()),afterReconnect,'old result cannot navigate after actual reconnect');
  const reconnect=await page.evaluate(()=>{const p=globalThis.__ridgeWorkspaceProbe;p.stopState();return {states:p.states,sameLink:p.oldLink===p.getLink(),sameUi:p.oldUi===p.ui};});
  assert.ok(reconnect.sameLink&&reconnect.sameUi,'actual same-adapter reconnect');
  report.checks.push({operation:'create',kind:'real-reconnect',...reconnect});
  await assertOriginals();
  await select();
  const unmountStart=await begin('newWorkspace','createWorkspace');
  assert.ok((await receipt(unmountStart,'createWorkspace')).value);
  const beforeUnmount=await page.evaluate(()=>{const p=globalThis.__ridgeWorkspaceProbe;return {selection:p.ui.activePaneRef(),calls:p.calls.length};});
  await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.unmount());
  await expect(page.locator('.app-root')).toHaveCount(0);
  await finish();
  assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activePaneRef()),beforeUnmount.selection,'unmounted handler cannot navigate');
  assert.equal(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.calls.length),beforeUnmount.calls,'unmounted handler sends no switch');
  await assertOriginals();
  report.checks.push({operation:'create',kind:'component-unmount',originalProcessesPreserved:true});
  report.status = 'PASS';
  evidence.checks.push(...report.checks.map(r => JSON.stringify(r)));
  } catch(error) {
    report.status='FAIL'; report.error=String(error.stack??error);
    throw error;
  }
}
scenario.prepare=page=>page.addInitScript(()=>{
  const NativeSocket=globalThis.WebSocket;
  globalThis.WebSocket=class extends NativeSocket {constructor(...args){super(...args);(globalThis.__ridgeWorkspaceSockets??=[]).push(this);}};
  const NativePeer=globalThis.RTCPeerConnection;
  if(NativePeer)globalThis.RTCPeerConnection=class extends NativePeer {constructor(...args){super(...args);(globalThis.__ridgeWorkspacePeers??=[]).push(this);}};
});
const backend = resolve(process.env.RIDGE_TEST_KERNEL_BINARY ?? resolve(process.env.CARGO_TARGET_DIR ?? 'target','debug','ridge-kernel.exe'));
const hashes = { backend:createHash('sha256').update(await readFile(backend)).digest('hex'), tree:createHash('sha256').update(await readFile('src/remote/lib/WorkspaceTree.svelte')).digest('hex') };
try {
  await lan(scenario);
  if (!process.argv.includes('--lan-only')) await cloud(scenario);
  assert.equal(reports.length, process.argv.includes('--lan-only') ? 1 : 2);
  assert.ok(reports.every(r => r.status === 'PASS'),reports.find(r=>r.status!=='PASS')?.error);
} finally {
  await writeFile(join(evidenceDir,'matrix.json'), JSON.stringify({hashes,reports},null,2)+'\n');
  console.log(JSON.stringify({hashes,reports},null,2));
}
