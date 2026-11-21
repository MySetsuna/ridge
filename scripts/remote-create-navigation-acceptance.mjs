// Test instrumentation delays only real transport results; no pane IDs or replies are synthesized.
import assert from 'node:assert/strict';
import {createHash,randomUUID} from 'node:crypto';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {expect} from '@playwright/test';
const evidenceDir=resolve(process.env.RIDGE_NAVIGATION_EVIDENCE_DIR??'artifacts/chg136/navigation');
await mkdir(evidenceDir,{recursive:true});
process.env.RIDGE_CWD_EVIDENCE_DIR=evidenceDir;
const backendPath=resolve(process.env.RIDGE_TEST_KERNEL_BINARY??resolve(process.env.CARGO_TARGET_DIR??'target','debug','ridge-kernel.exe'));
const backend={path:backendPath,sha256:createHash('sha256').update(await readFile(backendPath)).digest('hex')};
const sourceFiles={};
for(const file of ['archive/spa/src/remote/MainApp.svelte','archive/spa/src/remote/BottomTabBar.svelte','archive/spa/src/remote/lib/WorkspaceTree.svelte','archive/spa/src/remote/lib/mobileRemoteUiState.svelte.ts','archive/spa/src/remote/lib/cloudRemote.ts','archive/remote-shared/src/shared/transport/wsRemote.ts']) sourceFiles[file]=createHash('sha256').update((await readFile(file,'utf8')).replaceAll('\r\n','\n')).digest('hex');
const config=join(evidenceDir,'navigation.vite.config.mjs');
const base=pathToFileURL(resolve('vite.remote.config.js')).href;
const instrument=(name)=>`
const createProbe = globalThis.__ridgeCreateProbe ??= { calls: [], hold: false };
const originalCreate = ${name}.prototype.createPane;
${name}.prototype.createPane = async function(...args) {
  createProbe.link = this;
  const row = { args, stage: 'started' }; createProbe.calls.push(row);
  let value, error;
  try { value = await originalCreate.apply(this,args); } catch (caught) { error = caught; }
  row.value = value; row.error = error ? String(error.message ?? error) : null; row.stage = 'completed';
  if (createProbe.hold) await new Promise(done => { createProbe.release = () => { createProbe.hold = false; done(); }; });
  if (error) throw error;
  return value;
};`;
await writeFile(config,`import base from ${JSON.stringify(base)};
export default { ...base, plugins: [{ name:'owned-create-receipt-delay', enforce:'pre', transform(code,id) {
  const file=id.split('?')[0].replaceAll('\\\\','/');
  if(file.endsWith('/transport/wsRemote.ts')) return code+${JSON.stringify(instrument('RemoteConnection'))};
  if(file.endsWith('/lib/cloudRemote.ts')) return code+${JSON.stringify(instrument('CloudRemoteConnection'))};
  if(file.endsWith('/remote/App.svelte')) return code.replaceAll('<MainAppComp {ws} />','<MainAppComp {ws} workspaceManagement={probeWorkspaceManagement} paneManagement={probePaneManagement} />').replace('</script>', ${JSON.stringify("let probeWorkspaceManagement=$state(true); let probePaneManagement=$state(true); globalThis.__ridgeCreateProbe ??= {calls:[],hold:false}; globalThis.__ridgeCreateProbe.setManagement = (workspace,pane) => {probeWorkspaceManagement=workspace;probePaneManagement=pane;}; globalThis.__ridgeCreateProbe.replaceAdapter = () => {const previous = ws; ws = new Proxy(previous,{get(target,key){const value=Reflect.get(target,key,target);return typeof value==='function'?value.bind(target):value;}});}; globalThis.__ridgeCreateProbe.restartAuth = () => {ws?.disconnect(); verified=false; transportSet=false; if(mode==='lan'){lanWs=new RemoteConnection();ws=lanWs;} else ws=null;};\n</script>")});
  if(file.endsWith('/remote/MainApp.svelte')) return code.replace('</script>', ${JSON.stringify("globalThis.__ridgeCreateProbe ??= {calls:[],hold:false}; globalThis.__ridgeCreateProbe.ui = ui; globalThis.__ridgeCreateProbe.getLink = () => ws; globalThis.__ridgeCreateProbe.mainCreate = handleCreatePane;\n</script>")});
} }, ...base.plugins] };
`);
process.env.RIDGE_CWD_PROBE_VITE_CONFIG=config;
const {lan,cloud}=await import('./remote-cwd-acceptance.mjs');
const reports=[];
async function scenario({page,root,workspaceId,panes,command,request,evidence,transport}) {
  const report={transport,scope:'Production components with test-only delay/navigation/adapter lifecycle hooks; real Kernel/PTYS, LAN HTTPS/TOTP/WSS and Cloud WebRTC/E2EE. Cloud account/signaling are loopback fixtures, not WAN or physical-phone proof. Positive MainApp creation uses its real handler; visible empty-state button is exercised against a real empty-graph failure.',checks:[]};
  reports.push(report);
  evidence.scope=report.scope; evidence.testInstrumentation=true; evidence.unmodifiedProductionBundle=false;
  await page.waitForFunction(()=>globalThis.__ridgeCreateProbe?.ui?.activeWorkspaceId);
  await command('set_user_default_cwd',{path:root});
  const second=(await request('POST','/v1/domain/workspaces',{name:'Create fence destination'})).workspace_id;
  const detail=await request('GET','/v1/domain/workspaces/'+second);
  const secondPane=detail.panes[0];
  const started=await request('POST','/v1/domain/ptys',{pty_id:secondPane,workspace_id:second,program:'cmd.exe',args:['/d','/q','/k'],cwd:root,env:{},role:'shell',cols:80,rows:24});
  assert.equal(started.ok,true,'real destination terminal started');
  const ptyRows=async()=>{
    const value=await request('GET','/v1/domain/ptys');
    const rows=Array.isArray(value)?value:value.ptys;
    assert.ok(Array.isArray(rows),'Runtime exposes the actual PTY list');
    return rows;
  };
  const initial=await ptyRows();
  const originalProcesses=initial.map(p=>({id:p.id??p.pty_id,pid:p.pid??p.child_pid}));
  assert.ok(originalProcesses.every(p=>p.id && Number.isInteger(p.pid)), 'actual process IDs available');
  for(const entry of ['tree','main-handler']) for(const navigation of ['none','workspace','pane','A-B-A','same-pane']) {
    await page.evaluate(({workspaceId,pane})=>globalThis.__ridgeCreateProbe.ui.navigate(workspaceId,pane),{workspaceId,pane:panes[0]});
    await page.waitForTimeout(100);
    if(entry==='tree' && !await page.locator('.pane-new').isVisible().catch(()=>false)) await page.locator('button.tree-trigger').tap();
    const before=await ptyRows();
    const callIndex=await page.evaluate(()=>{const probe=globalThis.__ridgeCreateProbe;probe.hold=true;return probe.calls.length;});
    if(entry==='tree') {
      await page.locator('.pane-new').tap();
      await page.locator('.pane-new').dispatchEvent('click');
    } else await page.evaluate(()=>{void globalThis.__ridgeCreateProbe.mainCreate();void globalThis.__ridgeCreateProbe.mainCreate();});
    await page.waitForFunction(index=>globalThis.__ridgeCreateProbe.calls[index]?.stage==='completed',callIndex,{timeout:20000});
    const receipt=await page.evaluate(index=>globalThis.__ridgeCreateProbe.calls[index],callIndex);
    assert.equal(receipt.error,null,'real creation succeeded');
    assert.ok(receipt.value,'real pane ID returned');
    assert.equal(receipt.args[1],workspaceId,'request kept its original workspace');
    assert.equal((await ptyRows()).length,before.length+1,'exactly one real PTY created');
    const source=await request('GET','/v1/domain/workspaces/'+workspaceId);
    assert.ok(source.panes.includes(receipt.value),'created pane belongs to the original workspace');
    if(navigation==='same-pane'){
      if(!await page.locator('.pane-row.active').isVisible().catch(()=>false)) await page.locator('button.tree-trigger').tap();
      await page.locator('.pane-row.active').tap();
    }
    await page.evaluate(async ({navigation,workspaceId,original,other,second,secondPane})=>{
      const probe=globalThis.__ridgeCreateProbe;
      if(navigation==='workspace'){ await probe.getLink().switchWorkspace(second); probe.ui.navigate(second,secondPane); }
      if(navigation==='pane') probe.ui.navigate(workspaceId,other);
      if(navigation==='A-B-A'){ await probe.getLink().switchWorkspace(second); probe.ui.navigate(second,secondPane); await probe.getLink().switchWorkspace(workspaceId); probe.ui.navigate(workspaceId,original); }
      probe.release();
    },{navigation,workspaceId,original:panes[0],other:panes[1],second,secondPane});
    const expected=navigation==='workspace'?{workspaceId:second,paneId:secondPane}:{workspaceId,paneId:navigation==='none'?receipt.value:navigation==='pane'?panes[1]:panes[0]};
    await expect.poll(()=>page.evaluate(()=>globalThis.__ridgeCreateProbe.ui.activePaneRef()),{timeout:10000}).toEqual(expected);
    await page.waitForTimeout(150);
    assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeCreateProbe.ui.activePaneRef()),expected,'late updates did not restore the old selection');
    assert.equal(await page.evaluate(()=>globalThis.__ridgeCreateProbe.calls.length),callIndex+1,'duplicate activation did not repeat the create request');
    const current=await ptyRows();
    for(const original of originalProcesses){const live=current.find(p=>(p.id??p.pty_id)===original.id);assert.ok(live,'original terminal survived');assert.equal(live.pid??live.child_pid,original.pid,'original process retained');}
    report.checks.push({entry,navigation,created:receipt.value,workspaceId,selection:expected,singleCreate:true,originalProcessesPreserved:true});
  }
  async function select(workspace,pane){
    await page.evaluate(async ({workspace,pane})=>{const p=globalThis.__ridgeCreateProbe;if(!await p.getLink().switchWorkspace(workspace)) throw Error('fixture workspace switch rejected');p.ui.navigate(workspace,pane);},{workspace,pane});
    await page.waitForTimeout(100);
  }
  async function begin(entry){
    if(entry==='tree' && !await page.locator('.pane-new').isVisible().catch(()=>false)) await page.locator('button.tree-trigger').tap();
    const index=await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;p.hold=true;return p.calls.length;});
    if(entry==='tree') await page.locator('.pane-new').tap();
    else await page.evaluate(()=>{void globalThis.__ridgeCreateProbe.mainCreate();});
    await page.waitForFunction(index=>globalThis.__ridgeCreateProbe.calls[index]?.stage==='completed',index,{timeout:20000});
    return {index,...await page.evaluate(index=>globalThis.__ridgeCreateProbe.calls[index],index)};
  }
  async function release(){await page.evaluate(()=>globalThis.__ridgeCreateProbe.release());await page.waitForTimeout(150);}
  for(const entry of ['tree','main-handler']){
    report.phase=entry+' adapter identity replacement';
    await select(workspaceId,panes[0]);
    const receipt=await begin(entry);assert.equal(receipt.error,null);
    await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;p.previousLink=p.getLink();p.replaceAdapter();});
    await page.waitForFunction(()=>{const p=globalThis.__ridgeCreateProbe;return p.previousLink!==p.getLink();});
    await release();
    assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeCreateProbe.ui.activePaneRef()),{workspaceId,paneId:panes[0]});
    report.checks.push({entry,kind:'adapter-replacement',lateNavigation:false});
  }
  for(const entry of ['tree','main-handler']){
    report.phase=entry+' same-adapter network reconnect';
    await select(workspaceId,panes[0]);
    const receipt=await begin(entry);assert.equal(receipt.error,null);
    await page.evaluate(transport=>{
      const p=globalThis.__ridgeCreateProbe;p.previousLink=p.getLink();p.oldUi=p.ui;p.epochStates=[];
      p.stopEpoch=p.getLink().onStateChange(state=>p.epochStates.push(state));
      if(transport==='lan') p.getLink().ws.close(3001,'owned reconnect test');
      else {const peer=globalThis.__ridgeOwnedPeerConnections?.findLast(peer=>peer.connectionState==='connected');if(!peer) throw Error('Missing real Cloud PeerConnection');peer.close();}
    },transport);
    try {
      await page.waitForFunction(()=>{const p=globalThis.__ridgeCreateProbe;return p.epochStates.some(state=>state!=='connected') && p.getLink().state()==='connected';},undefined,{timeout:30000});
    } catch(error) {
      report.reconnectObservation=await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;return {states:p.epochStates,linkState:p.getLink().state(),peers:globalThis.__ridgeOwnedPeerConnections?.map(peer=>({connection:peer.connectionState,ice:peer.iceConnectionState})),channels:globalThis.__ridgeOwnedDataChannels?.map(channel=>({label:channel.label,state:channel.readyState}))};});
      throw error;
    }
    assert.equal(await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;return p.previousLink===p.getLink() && p.oldUi===p.ui;}),true,'same adapter and component survived a real channel replacement');
    await release();
    assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeCreateProbe.ui.activePaneRef()),{workspaceId,paneId:panes[0]},'old result cannot navigate a reconnected adapter');
    const states=await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;p.stopEpoch();return p.epochStates;});
    report.checks.push({entry,kind:'same-adapter-network-reconnect',states,lateNavigation:false});
  }
  const empty=(await request('POST','/v1/domain/workspaces',{name:'Owned empty graph denial'})).workspace_id;
  const cleared=await request('PUT','/v1/domain/workspaces/'+empty+'/topology',{pane_tree:{root:{Split:{direction:'Horizontal',ratios:[],children:[]}},panes:{}}});
  assert.equal(cleared.ok,true,'empty graph fixture accepted by Runtime');
  report.phase='independent creation management permissions';
  await select(empty,null);
  const permissionCalls=await page.evaluate(()=>globalThis.__ridgeCreateProbe.calls.length);
  await page.evaluate(()=>globalThis.__ridgeCreateProbe.setManagement(false,true));
  await expect(page.locator('.create-btn')).toBeVisible({timeout:10000});
  await page.evaluate(()=>globalThis.__ridgeCreateProbe.setManagement(true,false));
  await expect(page.locator('.create-btn')).toHaveCount(0);
  await page.evaluate(()=>globalThis.__ridgeCreateProbe.mainCreate());
  assert.equal(await page.evaluate(()=>globalThis.__ridgeCreateProbe.calls.length),permissionCalls,'denied pane operation sent no request');
  await page.evaluate(()=>globalThis.__ridgeCreateProbe.setManagement(true,true));
  report.checks.push({kind:'independent-management-permissions',panePermissionControlsEntry:true,noDeniedRequest:true});
  for(const entry of ['tree','main-button']) for(const stale of [true,false]){
    report.phase=entry+' real empty-graph denial, stale='+stale;
    await select(empty,null);
    await expect(page.locator('.create-btn')).toBeVisible({timeout:10000});
    if(entry==='main-button' && await page.locator('.tree-backdrop').count()) await page.locator('.tree-backdrop').tap({position:{x:10,y:20}});
    const count=(await ptyRows()).length;
    let receipt;
    if(entry==='main-button'){
      const index=await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;p.hold=true;return p.calls.length;});
      await page.locator('.create-btn').tap();
      await page.waitForFunction(index=>globalThis.__ridgeCreateProbe.calls[index]?.stage==='completed',index,{timeout:20000});
      receipt={index,...await page.evaluate(index=>globalThis.__ridgeCreateProbe.calls[index],index)};
    } else receipt=await begin(entry);
    assert.ok(receipt.error,'real empty graph cannot create a pane by splitting');
    assert.equal(receipt.args[1],empty);
    if(stale) await select(workspaceId,panes[0]);
    await release();
    if(stale) await select(empty,null);
    const alert=entry==='tree'?page.locator('.tree-err'):page.locator('.create-error');
    if(stale) await expect(alert).toHaveCount(0);
    else { await expect(alert).toContainText(receipt.error); await select(workspaceId,panes[0]); await expect(alert).toHaveCount(0); await select(empty,null); await expect(alert).toHaveCount(0); }
    assert.equal((await ptyRows()).length,count,'denial did not create a PTY or repeat the operation');
    assert.equal(await page.evaluate(()=>globalThis.__ridgeCreateProbe.calls.length),receipt.index+1);
    report.checks.push({entry,kind:'real-business-rejection',stale,reason:receipt.error,visibleButton:entry==='main-button',noPtyCreated:true});
  }
  for(const entry of ['tree','main-handler']){
    report.phase=entry+' removed workspace';
    const temporary=(await request('POST','/v1/domain/workspaces',{name:'Owned removable create source'})).workspace_id;
    const detail=await request('GET','/v1/domain/workspaces/'+temporary);const first=detail.panes[0];
    const started=await request('POST','/v1/domain/ptys',{pty_id:first,workspace_id:temporary,program:'cmd.exe',args:['/d','/q','/k'],cwd:root,env:{},role:'shell',cols:80,rows:24});assert.equal(started.ok,true);
    const normalize=path=>path?.replaceAll('\\','/').replace(/\/+$/,'').toLowerCase();
    const deadline=Date.now()+4000;
    let observed,attempts=0;
    do {
      observed=await request('POST','/v1/domain/commands',{method:'get_pane_cwd',args:{workspaceId:temporary,paneId:first},native:true,roots:[],connectionId:randomUUID()});
      attempts+=1;
      if(observed.ok&&normalize(observed.value)===normalize(root))break;
      await new Promise(done=>setTimeout(done,25));
    } while(Date.now()<deadline);
    (report.initializationObservations??=[]).push({entry,workspaceId:temporary,paneId:first,attempts,observed});
    assert.ok(observed.ok&&normalize(observed.value)===normalize(root),'private parent cwd must be actually observable before testing creation/removal: '+JSON.stringify(observed));
    await select(temporary,first);
    const receipt=await begin(entry);assert.equal(receipt.error,null);
    await command('close_workspace',{workspaceId:temporary});
    await select(workspaceId,panes[0]);await release();
    assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeCreateProbe.ui.activePaneRef()),{workspaceId,paneId:panes[0]});
    const list=await page.evaluate(()=>globalThis.__ridgeCreateProbe.getLink().listWorkspaces());assert.ok(!list.workspaces.some(row=>row.id===temporary),'closed workspace not resurrected');
    report.checks.push({entry,kind:'target-removed',lateNavigation:false,resurrected:false});
  }
  for(const entry of ['tree','main-handler']){
    report.phase=entry+' real reauthentication';
    await select(workspaceId,panes[0]);
    const receipt=await begin(entry);assert.equal(receipt.error,null);
    await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;p.oldUi=p.ui;p.previousLink=p.getLink();p.restartAuth();});
    const input=page.locator('input[inputmode="numeric"][maxlength="6"]');
    await expect.poll(async()=>await input.isVisible().catch(()=>false)||await page.evaluate(()=>{const p=globalThis.__ridgeCreateProbe;return p.ui!==p.oldUi;}),{timeout:20000}).toBe(true);
    if(await input.isVisible()){await input.fill(String((await command('get_remote_info')).totpCode));await input.press('Enter');}
    await page.waitForFunction(()=>{const p=globalThis.__ridgeCreateProbe;return p.ui!==p.oldUi && p.previousLink!==p.getLink() && p.getLink().state()==='connected' && p.ui.activePaneRef();},undefined,{timeout:25000});
    const selected=await page.evaluate(()=>globalThis.__ridgeCreateProbe.ui.activePaneRef());
    await release();
    assert.deepEqual(await page.evaluate(()=>globalThis.__ridgeCreateProbe.ui.activePaneRef()),selected,'old connection receipt cannot navigate the replacement');
    report.checks.push({entry,kind:'real-reauthentication',transportReplaced:true,lateNavigation:false});
  }
  for(const original of originalProcesses){const live=(await ptyRows()).find(p=>(p.id??p.pty_id)===original.id);assert.ok(live);assert.equal(live.pid??live.child_pid,original.pid);}
  report.originalProcessesPreserved=true;
  report.status='PASS';
  evidence.checks.push(...report.checks.map(row=>`${row.entry}: ${row.kind??row.navigation}; real transport/Runtime assertions`));
}
scenario.prepare = page => page.addInitScript(() => {
  const Native=globalThis.RTCPeerConnection;
  if(Native)globalThis.RTCPeerConnection=class extends Native {constructor(...args){super(...args);(globalThis.__ridgeOwnedPeerConnections??=[]).push(this);}};
  if (!globalThis.RTCDataChannel) return;
  const original = RTCDataChannel.prototype.send;
  RTCDataChannel.prototype.send = function(...args) {
    const channels = globalThis.__ridgeOwnedDataChannels ??= [];
    if (!channels.includes(this)) channels.push(this);
    return original.apply(this,args);
  };
});
try {
  await lan(scenario);
  await cloud(scenario);
  assert.equal(reports.length,2);
  assert.ok(reports.every(r=>r.status==='PASS' && r.checks.length===23));
} finally {
  await writeFile(join(evidenceDir,'matrix.json'),JSON.stringify({backend,sourceFiles,processPolicy:'Private functional fixtures allow non-breakaway children; not native survival evidence',reports},null,2)+'\n');
  console.log(JSON.stringify({backend,sourceFiles,processPolicy:'Private functional fixtures allow non-breakaway children; not native survival evidence',reports},null,2));
}
