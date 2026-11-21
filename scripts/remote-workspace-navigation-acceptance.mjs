// Actual production handlers and transports; instrumentation only delays real replies.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFile } from 'node:child_process';
import { mkdir, readFile, readdir, rename, writeFile } from 'node:fs/promises';
import { basename, dirname, join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { promisify } from 'node:util';
import { pathToFileURL } from 'node:url';
import { expect } from '@playwright/test';

const evidenceDir = resolve(process.env.RIDGE_WORKSPACE_NAVIGATION_EVIDENCE_DIR ?? 'artifacts/chg138/navigation');
await mkdir(evidenceDir, { recursive: true });
const exec = promisify(execFile);
async function restrictCatalog(root, blocked, transport) {
  const folder=resolve(root), parent=resolve(tmpdir());
  assert.equal(dirname(folder).toLowerCase(),parent.toLowerCase(),'ACL target is a direct owned temporary child');
  assert.match(basename(folder),/^ridge-mobile-(?:cwd|cloud)-[a-z0-9]+$/i);
  const backup=join(evidenceDir,transport+'-catalog-original-acl.txt');
  await exec('pwsh',['-NoLogo','-NoProfile','-NonInteractive','-Command',`
$ErrorActionPreference='Stop'
$folder=$env:RIDGE_CATALOG_ACL_ROOT
$acl=Get-Acl -LiteralPath $folder
if($env:RIDGE_CATALOG_ACL_BLOCK -eq '1') {
  [IO.File]::WriteAllText($env:RIDGE_CATALOG_ACL_BACKUP,$acl.Sddl)
  $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
  $deny=[Security.AccessControl.FileSystemAccessRule]::new($sid,[Security.AccessControl.FileSystemRights]::ListDirectory,[Security.AccessControl.InheritanceFlags]::None,[Security.AccessControl.PropagationFlags]::None,[Security.AccessControl.AccessControlType]::Deny)
  [void]$acl.AddAccessRule($deny)
} else {
  $acl.SetSecurityDescriptorSddlForm([IO.File]::ReadAllText($env:RIDGE_CATALOG_ACL_BACKUP),[Security.AccessControl.AccessControlSections]::Access)
}
Set-Acl -LiteralPath $folder -AclObject $acl
if($env:RIDGE_CATALOG_ACL_BLOCK -ne '1') {
  $expected=[Security.AccessControl.RawSecurityDescriptor]::new([IO.File]::ReadAllText($env:RIDGE_CATALOG_ACL_BACKUP))
  $actual=[Security.AccessControl.RawSecurityDescriptor]::new((Get-Acl -LiteralPath $folder).Sddl)
  $before=[byte[]]::new($expected.DiscretionaryAcl.BinaryLength);$expected.DiscretionaryAcl.GetBinaryForm($before,0)
  $after=[byte[]]::new($actual.DiscretionaryAcl.BinaryLength);$actual.DiscretionaryAcl.GetBinaryForm($after,0)
  # Windows may annotate restored inherited ACEs with SE_DACL_AUTO_INHERITED.
  # Compare exact ACE bytes and every remaining descriptor control bit.
  $flags=-bnot [int][Security.AccessControl.ControlFlags]::DiscretionaryAclAutoInherited
  if([Convert]::ToBase64String($before) -ne [Convert]::ToBase64String($after) -or $expected.Owner -ne $actual.Owner -or $expected.Group -ne $actual.Group -or (([int]$expected.ControlFlags -band $flags) -ne ([int]$actual.ControlFlags -band $flags))) { throw 'Private directory access rules were not restored exactly.' }
}
`],{windowsHide:true,timeout:10000,env:{...process.env,RIDGE_CATALOG_ACL_ROOT:folder,RIDGE_CATALOG_ACL_BACKUP:backup,RIDGE_CATALOG_ACL_BLOCK:blocked?'1':'0'}});
}
process.env.RIDGE_CWD_EVIDENCE_DIR = evidenceDir;
const config = join(evidenceDir, 'workspace-navigation.vite.config.mjs');
const instrument = name => `
globalThis.__ridgeWorkspaceProbe ??= { calls: [], hold: null };
for (const method of ['createWorkspace','openWorkspaceFromFile','switchWorkspace','closeWorkspace','closePane','listSavedWorkspaceFiles','listWorkspacePanes']) {
  const original = ${name}.prototype[method];
  ${name}.prototype[method] = async function(...args) {
    const probe = globalThis.__ridgeWorkspaceProbe;
    const held = probe.hold === method && (probe.holdArgument==null || probe.holdArgument===args[0]);
    if(held) {probe.hold=null;probe.holdArgument=null;}
    const row = { method, args, stage: 'started' }; const index=probe.calls.push(row)-1;row.index=index;
    let value, error;
    try { value = await original.apply(this,args); } catch(caught) { error = caught; }
    Object.assign(row,{value,error:error?String(error.message??error):null,stage:'completed'});
    if(held) await new Promise(done=>{const release=()=>done();(probe.releases??={})[index]=release;probe.release=release;});
    if(error) throw error;
    return value;
  };
}`;
const treeHooks = `
globalThis.__ridgeWorkspaceProbe ??= { calls: [], hold: null };
globalThis.__ridgeWorkspaceProbe.tree = { newWorkspace, openSavedFile, openSavedSheet, closeSaved, fetchPeek, switchWorkspace, selectPaneInWorkspace,
  closeWorkspace: id => closeWorkspace({stopPropagation(){}},id),
  closePane: id => closePaneRow({stopPropagation(){}},id),
  invalidatePeek: id => queryClient.invalidateQueries({queryKey:remoteQueryKeys.panes(remoteSessionId(ws),id),refetchType:'none'}),
  peekQuery: id => queryClient.getQueryData(remoteQueryKeys.panes(remoteSessionId(ws),id)),
  getLink: () => ws,
  state: () => ({busy,err,savedErr,savedOpen,savedLoading,savedList,readEpoch,peeked:Object.fromEntries(peekedPanes),peekErrors:Object.fromEntries(peekErrors),activeWorkspaceId,activePaneId}) };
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
      const callsBeforeRelease = await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.calls.filter(row=>!row.method.startsWith('list')).length);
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
        assert.equal(await page.evaluate(() => globalThis.__ridgeWorkspaceProbe.calls.filter(row=>!row.method.startsWith('list')).length), callsBeforeRelease, 'late result sent no follow-up mutation');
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
  const targetStarted=await request('POST','/v1/domain/ptys',{pty_id:targetPane,workspace_id:targetWorkspace,program:'cmd.exe',args:['/d','/q','/k'],cwd:root,env:{},role:'shell',cols:80,rows:24});
  assert.equal(targetStarted.ok,true,'private read target explicitly started before later split operations');
  const targetProcess=(await rows()).find(p=>(p.id??p.pty_id)===targetPane);
  assert.ok(targetProcess&&Number.isInteger(targetProcess.pid??targetProcess.child_pid));
  originals.push({id:targetPane,pid:targetProcess.pid??targetProcess.child_pid});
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
  const receipt = async (start,method,target) => {
    try {await page.waitForFunction(({start,method,target})=>globalThis.__ridgeWorkspaceProbe.calls.slice(start).some(r=>r.method===method&&(target==null||r.args[0]===target)&&r.stage==='completed'),{start,method,target});}
    catch(error){report.waitDebug=await page.evaluate(({start,method,target})=>{const p=globalThis.__ridgeWorkspaceProbe;return {start,method,target,calls:p.calls.slice(start),state:p.tree.state()};},{start,method,target});throw error;}
    return page.evaluate(({start,method,target})=>globalThis.__ridgeWorkspaceProbe.calls.slice(start).find(r=>r.method===method&&(target==null||r.args[0]===target)),{start,method,target});
  };
  async function addPrivatePane(workspace) {
    const layout=await request('GET','/v1/domain/workspaces/'+workspace);
    const split=await request('POST','/v1/domain/workspaces/'+workspace+'/split',{pane_id:layout.panes[0],direction:'horizontal'});
    assert.equal(split.ok,true,JSON.stringify(split));
    const started=await request('POST','/v1/domain/ptys',{pty_id:split.pane_id,workspace_id:workspace,program:'cmd.exe',args:['/d','/q','/k'],cwd:root,env:{},role:'shell',cols:80,rows:24});
    assert.equal(started.ok,true,'actual private pane explicitly started');
    return split.pane_id;
  }
  async function openPicker() {
    if(!await page.locator('.tree-head-actions').isVisible())await page.locator('button.tree-trigger').tap();
    await page.locator('.tree-head-actions .tree-add').first().tap();
    await expect(page.locator('.saved-popup')).toBeVisible();
  }
  const holdCatalog=()=>page.evaluate(()=>{const p=globalThis.__ridgeWorkspaceProbe;p.hold='listSavedWorkspaceFiles';return p.calls.length;});
  const releaseAt=start=>page.evaluate(start=>{const p=globalThis.__ridgeWorkspaceProbe;const row=p.calls.slice(start).find(row=>row.method==='listSavedWorkspaceFiles');p.releases[row.index]();},start);
  const catalogState=()=>page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.tree.state());
  const older=await holdCatalog();
  await openPicker();await receipt(older,'listSavedWorkspaceFiles');
  await page.locator('.saved-popup .tree-add').tap();
  const freshWorkspace=(await request('POST','/v1/domain/workspaces',{name:'Independent newer catalog fixture'})).workspace_id;
  const freshFile=await request('POST','/v1/domain/workspace-files',{operation:'save',workspaceId:freshWorkspace,name:'Newer catalog fixture'});
  assert.equal(freshFile.ok,true,JSON.stringify(freshFile));
  await openPicker();
  await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
  const newerPaths=(await catalogState()).savedList.map(row=>row.path).sort();
  assert.ok(newerPaths.includes(freshFile.value.path));
  await releaseAt(older);await page.waitForTimeout(100);
  assert.deepEqual((await catalogState()).savedList.map(row=>row.path).sort(),newerPaths,'old catalog cannot replace a reopened current catalog');
  report.checks.push({operation:'catalog',kind:'visible-reopen-old-success',currentFile:freshFile.value.path});
  await page.locator('.saved-popup .tree-add').tap();
  const firstPending=await holdCatalog();await openPicker();await receipt(firstPending,'listSavedWorkspaceFiles');
  await page.locator('.saved-popup .tree-add').tap();
  const secondPending=await holdCatalog();await openPicker();await receipt(secondPending,'listSavedWorkspaceFiles');
  await releaseAt(firstPending);await page.waitForTimeout(100);
  assert.equal((await catalogState()).savedLoading,true,'old finally cannot stop the newer pending loading state');
  await releaseAt(secondPending);
  await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
  report.checks.push({operation:'catalog',kind:'old-finally-keeps-current-loading'});
  await page.locator('.saved-popup .tree-add').tap();
  await restrictCatalog(root,true,transport);
  let rejected;
  try {
    const index=await holdCatalog();await openPicker();rejected=await receipt(index,'listSavedWorkspaceFiles');
    assert.ok(rejected.error,'actual directory enumeration rejection propagated');
    await releaseAt(index);
    await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
    assert.ok((await catalogState()).savedErr,'real directory failure visible');
    assert.deepEqual((await catalogState()).savedList.map(row=>row.path).sort(),newerPaths,'same-host failure kept last good catalog');
  } finally { await restrictCatalog(root,false,transport); }
  await page.locator('.saved-popup .tree-add').tap();
  await openPicker();await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
  assert.equal((await catalogState()).savedErr,'');
  assert.deepEqual((await catalogState()).savedList.map(row=>row.path).sort(),newerPaths,'explicit retry recovered actual directory');
  report.checks.push({operation:'catalog',kind:'real-directory-denial-and-retry',reason:rejected.error,aclRestored:true});
  await page.locator('.saved-popup .tree-add').tap();
  await restrictCatalog(root,true,transport);
  let staleFailure;
  try { staleFailure=await holdCatalog();await openPicker();assert.ok((await receipt(staleFailure,'listSavedWorkspaceFiles')).error); }
  finally { await restrictCatalog(root,false,transport); }
  await page.locator('.saved-popup .tree-add').tap();await openPicker();
  await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
  await releaseAt(staleFailure);await page.waitForTimeout(100);
  assert.equal((await catalogState()).savedErr,'','old actual failure did not pollute current successful catalog');
  assert.deepEqual((await catalogState()).savedList.map(row=>row.path).sort(),newerPaths);
  report.checks.push({operation:'catalog',kind:'stale-real-directory-failure',aclRestored:true});
  await page.locator('.saved-popup .tree-add').tap();
  assert.equal(dirname(resolve(root)).toLowerCase(),resolve(tmpdir()).toLowerCase());
  assert.match(basename(root),/^ridge-mobile-(?:cwd|cloud)-[a-z0-9]+$/i);
  const archived=join(root,'catalog-read-archive');await mkdir(archived);
  const savedFiles=(await readdir(root,{withFileTypes:true})).filter(row=>row.isFile()&&row.name.endsWith('.ridge')).map(row=>row.name);
  assert.ok(savedFiles.length>0);
  const moved=[];
  try {
    for(const name of savedFiles){await rename(join(root,name),join(archived,name));moved.push(name);}
    await openPicker();await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
    assert.deepEqual((await catalogState()).savedList,[],'actual empty directory remains an empty success');
    assert.equal((await catalogState()).savedErr,'');
  } finally {
    const restored=await Promise.allSettled(moved.map(name=>rename(join(archived,name),join(root,name))));
    const failures=restored.filter(row=>row.status==='rejected').map(row=>row.reason);
    if(failures.length)throw new AggregateError(failures,'Private saved files could not be restored; originals retained in catalog-read-archive');
  }
  report.checks.push({operation:'catalog',kind:'real-empty-directory',privateFilesRestored:true});
  await page.locator('.saved-popup .tree-add').tap();
  const paneRead=await holdCatalog();await openPicker();await receipt(paneRead,'listSavedWorkspaceFiles');
  await page.evaluate(({workspaceId,pane})=>globalThis.__ridgeWorkspaceProbe.ui.select(workspaceId,pane),{workspaceId,pane:panes[1]});
  await releaseAt(paneRead);await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
  assert.equal((await catalogState()).savedOpen,true,'same-host pane navigation does not reset a host catalog');
  assert.deepEqual((await catalogState()).savedList.map(row=>row.path).sort(),newerPaths);
  report.checks.push({operation:'catalog',kind:'same-host-pane-navigation'});
  await page.locator('.saved-popup .tree-add').tap();
  const replacedCatalog=await holdCatalog();await openPicker();await receipt(replacedCatalog,'listSavedWorkspaceFiles');
  await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.replaceAdapter());
  await expect(page.locator('.saved-popup')).toHaveCount(0);
  assert.deepEqual((await catalogState()).savedList,[],'replacement clears previous connection catalog');
  await openPicker();await expect.poll(async()=>(await catalogState()).savedLoading).toBe(false);
  await releaseAt(replacedCatalog);await page.waitForTimeout(100);
  assert.deepEqual((await catalogState()).savedList.map(row=>row.path).sort(),newerPaths);
  assert.equal((await catalogState()).savedErr,'');
  report.checks.push({operation:'catalog',kind:'connection-replacement'});
  await page.locator('.saved-popup .tree-add').tap();
  await select();
  await page.evaluate(target=>globalThis.__ridgeWorkspaceProbe.tree.invalidatePeek(target),targetWorkspace);
  const oldPeek=await page.evaluate(target=>{const p=globalThis.__ridgeWorkspaceProbe;p.hold='listWorkspacePanes';p.holdArgument=target;const start=p.calls.length;void p.tree.fetchPeek(target);return start;},targetWorkspace);
  const oldPeekReceipt=await receipt(oldPeek,'listWorkspacePanes',targetWorkspace);
  const authoritativeBefore=await request('GET','/v1/domain/workspaces/'+targetWorkspace);
  assert.ok(oldPeekReceipt.value.every(row=>authoritativeBefore.panes.includes(row.id)),'peek receipt belongs to the requested authoritative workspace');
  const addedPane=await addPrivatePane(targetWorkspace);
  assert.ok(addedPane&&!oldPeekReceipt.value.some(row=>row.id===addedPane));
  const previousEpoch=(await catalogState()).readEpoch;
  await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.replaceAdapter());
  await page.waitForFunction(epoch=>{const p=globalThis.__ridgeWorkspaceProbe;return p.tree.state().readEpoch>epoch&&p.tree.getLink()===p.getLink();},previousEpoch);
  assert.ok((await request('GET','/v1/domain/workspaces/'+targetWorkspace)).panes.includes(addedPane),'authoritative topology contains the real added pane');
  const freshPeek=await page.evaluate(target=>{const p=globalThis.__ridgeWorkspaceProbe;const start=p.calls.length;void p.tree.fetchPeek(target);return start;},targetWorkspace);
  const freshPeekReceipt=await receipt(freshPeek,'listWorkspacePanes',targetWorkspace);
  assert.ok(freshPeekReceipt.value.some(row=>row.id===addedPane),'replacement read completes before old connection receipt is released');
  await page.waitForFunction(({target,pane})=>globalThis.__ridgeWorkspaceProbe.tree.state().peeked[target]?.some(row=>row.id===pane),{target:targetWorkspace,pane:addedPane});
  await page.evaluate(({start,target})=>{const p=globalThis.__ridgeWorkspaceProbe;const row=p.calls.slice(start).find(row=>row.method==='listWorkspacePanes'&&row.args[0]===target);p.releases[row.index]();},{start:oldPeek,target:targetWorkspace});
  await page.waitForTimeout(100);
  assert.ok((await catalogState()).peeked[targetWorkspace].some(row=>row.id===addedPane),'old peek cannot replace new connection view');
  assert.ok((await page.evaluate(target=>globalThis.__ridgeWorkspaceProbe.tree.peekQuery(target),targetWorkspace)).some(row=>row.id===addedPane),'old peek cannot poison the new connection Query cache');
  assert.equal((await catalogState()).peekErrors[targetWorkspace],undefined);
  report.checks.push({operation:'peek',kind:'connection-replacement',newPane:addedPane,cachePreserved:true});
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
  const reconnectWorkspace=(await request('POST','/v1/domain/workspaces',{name:'Dedicated reconnect read target'})).workspace_id;
  const reconnectLeaf=(await request('GET','/v1/domain/workspaces/'+reconnectWorkspace)).panes[0];
  await page.evaluate(target=>globalThis.__ridgeWorkspaceProbe.tree.fetchPeek(target),reconnectWorkspace);
  assert.ok((await page.evaluate(target=>globalThis.__ridgeWorkspaceProbe.tree.peekQuery(target),reconnectWorkspace)).some(row=>row.id===reconnectLeaf),'real last-good read primed for reconnect retention');
  const reconnectCatalog=await holdCatalog();await openPicker();await receipt(reconnectCatalog,'listSavedWorkspaceFiles');
  await page.evaluate(target=>globalThis.__ridgeWorkspaceProbe.tree.invalidatePeek(target),reconnectWorkspace);
  const reconnectPeek=await page.evaluate(target=>{const p=globalThis.__ridgeWorkspaceProbe;p.hold='listWorkspacePanes';p.holdArgument=target;const start=p.calls.length;void p.tree.fetchPeek(target);return start;},reconnectWorkspace);
  const reconnectPeekReceipt=await receipt(reconnectPeek,'listWorkspacePanes',reconnectWorkspace);
  const reconnectPane=await addPrivatePane(reconnectWorkspace);
  assert.ok(reconnectPane&&!reconnectPeekReceipt.value.some(row=>row.id===reconnectPane));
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
  assert.ok((await page.evaluate(target=>globalThis.__ridgeWorkspaceProbe.tree.peekQuery(target),reconnectWorkspace)).some(row=>row.id===reconnectLeaf),'reconnect retained the confirmed same-host Query data');
  const afterReconnectPeek=await page.evaluate(target=>{const p=globalThis.__ridgeWorkspaceProbe;const start=p.calls.length;void p.tree.invalidatePeek(target);void p.tree.fetchPeek(target);return start;},reconnectWorkspace);
  const afterReconnectReceipt=await receipt(afterReconnectPeek,'listWorkspacePanes',reconnectWorkspace);
  assert.ok(afterReconnectReceipt.value.some(row=>row.id===reconnectPane));
  await page.waitForFunction(({target,pane})=>globalThis.__ridgeWorkspaceProbe.tree.peekQuery(target)?.some(row=>row.id===pane),{target:reconnectWorkspace,pane:reconnectPane});
  await page.evaluate(({start,target})=>{const p=globalThis.__ridgeWorkspaceProbe;const row=p.calls.slice(start).find(row=>row.method==='listWorkspacePanes'&&row.args[0]===target);p.releases[row.index]();},{start:reconnectPeek,target:reconnectWorkspace});
  await page.waitForTimeout(100);
  assert.ok((await page.evaluate(target=>globalThis.__ridgeWorkspaceProbe.tree.peekQuery(target),reconnectWorkspace)).some(row=>row.id===reconnectPane),'old same-adapter peek cannot overwrite new-generation Query data');
  report.checks.push({operation:'peek',kind:'real-reconnect',sameAdapterCachePreserved:true});
  await finish();
  await releaseAt(reconnectCatalog);await page.waitForTimeout(100);
  assert.equal((await catalogState()).savedOpen,false,'real reconnect closes the previous generation catalog');
  assert.deepEqual((await catalogState()).savedList,[]);
  assert.equal((await catalogState()).savedErr,'');
  report.checks.push({operation:'catalog',kind:'real-reconnect',oldReceiptIgnored:true});
  assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activePaneRef()),afterReconnect,'old result cannot navigate after actual reconnect');
  const reconnect=await page.evaluate(()=>{const p=globalThis.__ridgeWorkspaceProbe;p.stopState();return {states:p.states,sameLink:p.oldLink===p.getLink(),sameUi:p.oldUi===p.ui};});
  assert.ok(reconnect.sameLink&&reconnect.sameUi,'actual same-adapter reconnect');
  report.checks.push({operation:'create',kind:'real-reconnect',...reconnect});
  await assertOriginals();
  await select();
  const unmountCatalog=await holdCatalog();await openPicker();await receipt(unmountCatalog,'listSavedWorkspaceFiles');
  const unmountStart=await begin('newWorkspace','createWorkspace');
  assert.ok((await receipt(unmountStart,'createWorkspace')).value);
  const beforeUnmount=await page.evaluate(()=>{const p=globalThis.__ridgeWorkspaceProbe;return {selection:p.ui.activePaneRef(),calls:p.calls.filter(row=>!row.method.startsWith('list')).length};});
  await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.unmount());
  await expect(page.locator('.app-root')).toHaveCount(0);
  const disposedCatalog=await catalogState();
  await finish();
  await releaseAt(unmountCatalog);await page.waitForTimeout(100);
  const afterDisposedCatalog=await catalogState();
  assert.deepEqual([afterDisposedCatalog.savedList,afterDisposedCatalog.savedLoading,afterDisposedCatalog.savedErr],[disposedCatalog.savedList,disposedCatalog.savedLoading,disposedCatalog.savedErr],'disposed catalog ignores its late reply and finally');
  report.checks.push({operation:'catalog',kind:'component-unmount',oldReceiptIgnored:true});
  assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.ui.activePaneRef()),beforeUnmount.selection,'unmounted handler cannot navigate');
  assert.equal(await page.evaluate(()=>globalThis.__ridgeWorkspaceProbe.calls.filter(row=>!row.method.startsWith('list')).length),beforeUnmount.calls,'unmounted handler sends no switch');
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
const hashes = { backend:createHash('sha256').update(await readFile(backend)).digest('hex') };
for(const path of ['archive/spa/src/remote/lib/WorkspaceTree.svelte','archive/spa/src/remote/lib/cloudRemote.ts','scripts/remote-workspace-navigation-acceptance.mjs']) hashes[path]=createHash('sha256').update((await readFile(path,'utf8')).replaceAll('\r\n','\n')).digest('hex');
try {
  await lan(scenario);
  if (!process.argv.includes('--lan-only')) await cloud(scenario);
  assert.equal(reports.length, process.argv.includes('--lan-only') ? 1 : 2);
  assert.ok(reports.every(r => r.status === 'PASS'),reports.find(r=>r.status!=='PASS')?.error);
} finally {
  await writeFile(join(evidenceDir,'matrix.json'), JSON.stringify({hashes,reports},null,2)+'\n');
  console.log(JSON.stringify({hashes,reports},null,2));
}
