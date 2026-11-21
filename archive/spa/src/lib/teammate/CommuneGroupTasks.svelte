<script lang="ts">
  import { onDestroy } from 'svelte';
  import { locale } from '$lib/i18n/locale';
  import { t } from '$lib/i18n';
  import { communeRuntimeLabel, communeText, type CommuneUiTextKey } from './communeUiText';
  import { communeGroupDispatch, nativeGroupDispatchOwner } from './communeGroupDispatch';
  import type { AgentHistoryReply, CommuneGroupDispatchRequest, CommuneGroupTask } from '../../../../remote-shared/src/shared/transport/wsRemote';
  interface Member {id:string;name:string;workspaceId?:string;workspaceName?:string;paneId?:string;generation?:number;lease?:string;online?:boolean;canSend?:boolean}
  interface Props {
    compact?: boolean;
    workspaceId?: string;
    groupScope?: 'host';
    dispatchOwner?: object;
    group: {id:string;revision?:number;memberAgentIds:readonly string[]};
    members: readonly Member[];
    tasks?: readonly CommuneGroupTask[];
    submit?: (request:CommuneGroupDispatchRequest) => Promise<CommuneGroupTask>;
    cancel?: (id:string) => Promise<CommuneGroupTask>;
    read?: (request:{workspaceId?:string;groupScope?:'host';groupTaskId:string;objectiveMemberId?:string;objectiveCursor?:string}) => Promise<CommuneGroupTask>;
    readEvent?: (request:{workspaceId:string;textCursor:string}) => Promise<AgentHistoryReply[]>;
    onRefresh?: () => void | Promise<void>;
  }
  let {compact=false,workspaceId,groupScope,dispatchOwner=nativeGroupDispatchOwner,group,members,tasks=[],submit,cancel,read,readEvent,onRefresh}: Props = $props();
  const dispatch = $derived(communeGroupDispatch(dispatchOwner, groupScope ?? workspaceId ?? '', group.id));
  const mode = $derived($dispatch.draft.mode);
  const selected = $derived($dispatch.draft.selected);
  const selectedRevision = $derived($dispatch.draft.selectedRevision);
  const message = $derived($dispatch.draft.message);
  const objectives = $derived($dispatch.draft.objectives);
  let operationBusy = $state(false);
  const busy = $derived(operationBusy || $dispatch.busy);
  let error = $state('');
  let received = $state<CommuneGroupTask>();
  let version = 0;
  let currentScope = '';
  let currentOwner: object | undefined;
  let detail = $state<CommuneGroupTask['objectiveDetail']>();
  let detailTask = $state('');
  let protocolDetail = $state<AgentHistoryReply>();
  let protocolOutput = $state('');
  const eligible = (member:Member) => member.online === true && member.canSend === true && typeof member.generation === 'number' && !!member.lease;
  const candidates = $derived(group.memberAgentIds.map(id => members.find(member => member.id === id) ?? {id,name:id}));
  const selectedIds = $derived(Object.keys(selected));
  const stale = $derived(selectedIds.length > 0 && (selectedRevision !== group.revision || selectedIds.some(id => {
    const member = candidates.find(member => member.id === id);
    return !member || !eligible(member) || member.generation !== selected[id].generation || member.lease !== selected[id].lease;
  })));
  const ready = $derived(!stale && selectedIds.length > 0 && selectedIds.length <= 32 && (mode === 'broadcast' ? !!message.trim() : selectedIds.every(id => !!objectives[id]?.trim())));
  const displayed = $derived.by(() => {
    const confirmed = new Map<string, CommuneGroupTask>();
    for (const task of [$dispatch.receipt, received, ...tasks]) {
      if (task) confirmed.set(task.groupTaskId, task);
    }
    return [...confirmed.values()].filter(task =>
      (groupScope === 'host' ? task.groupScope === 'host' : task.workspaceId === workspaceId) && task.groupId === group.id);
  });
  const ct = (key: CommuneUiTextKey, vars?: Record<string, string | number>) => communeText($locale, key, vars);
  const stateKeys: Record<string, CommuneUiTextKey> = {
    prepared:'taskPrepared', submitted:'taskSubmitted', queued:'taskQueued', dispatching:'taskDispatching', running:'taskRunning',
    waiting_permission:'taskWaitingPermission', reply_ended:'taskReplyEnded', cancelled:'taskCancelled', cancelled_before_dispatch:'taskCancelledBeforeDispatch',
    rejected:'taskRejected', delivery_failed:'taskDeliveryFailed', unknown:'taskUnknown', expired:'taskExpired', reported_completed:'taskReportedCompleted', reported_failed:'taskReportedFailed',
  };
  const stateLabel = (state: string) => stateKeys[state] ? ct(stateKeys[state]) : state;
  function resultSource(task: CommuneGroupTask, identity: CommuneGroupTask['children'][number]['member']) {
    const workspace = identity.workspaceId ?? task.workspaceId;
    const member = members.find(member => member.id === identity.agentId && member.workspaceId === workspace && member.paneId === identity.paneId);
    return `${member?.workspaceName ?? workspace?.slice(0,8) ?? ct('unknown')} · ${identity.paneId.slice(0,8)}`;
  }
  function commonCoverage(task: CommuneGroupTask) {
    const coverage = task.children[0]?.artifactCoverage;
    return coverage && task.children.every(child => child.artifactCoverage === coverage) ? coverage : undefined;
  }
  function toggle(member:Member) {
    if (selected[member.id]) { const next = {...selected}; delete next[member.id]; dispatch.edit({ selected: next }); }
    else if (eligible(member)) {
      dispatch.edit({ selectedRevision: selectedIds.length ? selectedRevision : group.revision,
        selected: {...selected,[member.id]:{generation:member.generation!,lease:member.lease!}} });
    }
  }
  async function send(original = false) {
    if (!submit || (!workspaceId && groupScope !== 'host') || busy || (!original && !ready)) return;
    const scope = workspaceId;
    const token = ++version;
    const request: CommuneGroupDispatchRequest | undefined = original ? undefined : {
      ...(groupScope === 'host' ? {groupScope} : {workspaceId}),groupId:group.id,groupRevision:selectedRevision!,groupAction:mode,
      message:mode === 'broadcast' ? message.trim() : '',idempotency_key:$dispatch.pending?.request.idempotency_key ?? crypto.randomUUID(),
      targets:selectedIds.map(agentId => ({agentId,...selected[agentId],...(mode === 'assign' ? {objective:objectives[agentId].trim()} : {})}))};
    error = '';
    const result = await dispatch.send(submit, request);
    if (!result || token !== version || scope !== workspaceId) return;
    try {
      await onRefresh?.();
    } catch (failure) { if (token === version) error = ct('operationFailed', {error:String(failure)}); }
  }
  async function cancelTask(id:string) {
    if (!cancel || busy) return;
    const token = ++version; operationBusy = true; error = '';
    try {
      const result = await cancel(id);
      if (token !== version) return;
      received = result;
      if (result.cancellationErrors?.length) error = result.cancellationErrors.map(item => `${item.memberId}: ${item.error}`).join('\n');
      await onRefresh?.();
    } catch (failure) { if (token === version) error = ct('operationFailed', {error:String(failure)}); }
    finally { if (token === version) operationBusy = false; }
  }
  async function readObjective(groupTaskId:string, member:string, cursor?:string) {
    if (!read || (!workspaceId && groupScope !== 'host') || busy) return;
    const token=++version; operationBusy=true; error='';
    try {
      const result=await read({...(groupScope === 'host' ? {groupScope} : {workspaceId}),groupTaskId,...(cursor?{objectiveCursor:cursor}:{objectiveMemberId:member})});
      if (token===version) {detail=result.objectiveDetail;detailTask=groupTaskId;}
    } catch (failure) {if (token===version) error=ct('operationFailed', {error:String(failure)});}
    finally {if (token===version) operationBusy=false;}
  }
  async function readOutput(id:string,cursor:string, sourceWorkspaceId=workspaceId) {
    if (!readEvent || !sourceWorkspaceId || busy) return;
    const token=++version;operationBusy=true;error='';
    try {
      const page=await readEvent({workspaceId:sourceWorkspaceId,textCursor:cursor});
      if (token===version) {protocolDetail=page[0];protocolOutput=id;}
    } catch (failure) {if (token===version) error=ct('operationFailed', {error:String(failure)});}
    finally {if (token===version) operationBusy=false;}
  }
  $effect(() => {
    const scope = `${groupScope ?? workspaceId}:${group.id}`;
    if (scope === currentScope && dispatchOwner === currentOwner) return;
    currentScope = scope; currentOwner = dispatchOwner; version++; received = undefined;
    operationBusy = false; error = '';
    detail=undefined; detailTask='';
    protocolDetail=undefined;protocolOutput='';
  });
  onDestroy(() => { version++; });
</script>

<section class:compact class="rg-commune-group-tasks" data-testid="commune-group-tasks">
  {#if submit}
    <details>
      <summary class="task-review">{ct(compact ? 'dispatchTask' : 'reviewDispatch')}</summary>
      <div class="task-composer">
        <label class="task-mode">{ct('action')}
          <select value={mode} onchange={event => dispatch.edit({mode:event.currentTarget.value as 'broadcast'|'assign'})} disabled={operationBusy} aria-label={ct('action')} class="task-select">
            <option value="broadcast">{ct('broadcast')}</option><option value="assign">{ct('assign')}</option>
          </select>
        </label>
        <ul class="task-entries">
          {#each candidates as member (member.id)}
            <li class="task-choice">
              <label class="task-choice-label"><input type="checkbox" checked={!!selected[member.id]} disabled={operationBusy || !eligible(member)} onchange={() => toggle(member)} aria-label={ct('selectMember', {name:member.name})} />
                <span>{member.name}{#if member.workspaceName}<small class="task-meta member-source" title={member.paneId}>{member.workspaceName}{member.paneId ? ` · ${member.paneId.slice(0,8)}` : ''}</small>{/if}</span><span class="task-meta">{member.online === true ? ct('online') : ct('offline')}{!eligible(member) ? ` · ${ct('noBinding')}` : ''}</span>
              </label>
              {#if mode === 'assign' && selected[member.id]}<textarea rows="2" value={objectives[member.id] ?? ''} oninput={event => dispatch.edit({objectives:{...objectives,[member.id]:event.currentTarget.value}})} disabled={operationBusy} aria-label={ct('memberTask', {name:member.name})} placeholder={ct('memberObjective')} class="task-editor"></textarea>{/if}
            </li>
          {/each}
        </ul>
        {#if mode === 'broadcast'}<textarea rows="2" value={message} oninput={event => dispatch.edit({message:event.currentTarget.value})} disabled={operationBusy} aria-label={ct('broadcastTarget')} placeholder={ct('broadcastPlaceholder')} class="task-editor"></textarea>{/if}
        {#if stale}<p role="status" class="task-warning">{ct('staleSelection')}<button onclick={() => dispatch.edit({selected:{},selectedRevision:undefined})} class="task-inline">{ct('clearSelection')}</button></p>{/if}
        <button disabled={busy || !ready} onclick={() => send()} class="task-submit">{ct('dispatch',{count:selectedIds.length})}</button>
      </div>
    </details>
  {/if}
  {#if error || $dispatch.error}<p role="alert" class="task-error">{error || ct('operationFailed',{error:$dispatch.error})}</p>{/if}
  {#if $dispatch.pending}
    <p role="status" class="task-meta">{ct('groupDispatchPending')}</p>
    <button disabled={busy || !submit} onclick={() => send(true)} class="task-link">{ct('retryDispatch')}</button>
  {/if}
  {#each displayed as task (task.groupTaskId)}
    {@const coverage = commonCoverage(task)}
    <article class="rg-commune-task" data-group-task-id={task.groupTaskId}>
      <header class="task-heading">
        <strong>{task.action === 'assign' ? ct('assign') : ct('broadcast')}</strong>
        <span class="task-meta">{ct('groupRevision',{revision:task.groupRevision})} · <time datetime={new Date(task.createdAt).toJSON() ?? undefined}>{new Date(task.createdAt).toLocaleString()}</time></span>
      </header>
      <ul class="task-results">
        {#each task.children as child (child.member.agentId)}
          <li data-child-state={child.state}>
            <p class="task-member">
              <span class="task-name">{members.find(member => member.id === child.member.agentId)?.name ?? child.member.agentId}</span>
              <span class="rg-task-state" data-state={child.state}>{stateLabel(child.state)}</span>
            </p>
            <p class="task-meta task-member-source" data-testid="commune-task-source">{resultSource(task, child.member)}</p>
            <p class="task-objective">{child.objective}{child.objectiveTruncated ? ct('objectiveExcerpt') : ''}</p>
            {#if read && child.objectiveTruncated}<button disabled={busy} onclick={() => readObjective(task.groupTaskId,child.member.agentId)} class="task-link">{ct('fullObjective')}</button>{/if}
            {#if detail && detailTask === task.groupTaskId && detail.memberId === child.member.agentId}
              <pre class="task-output">{detail.text}</pre>
              <p>{detail.offset+1}–{Math.min(detail.offset+4096,detail.length)} / {detail.length}
                {#if detail.previous}<button disabled={busy} onclick={() => readObjective(task.groupTaskId,child.member.agentId,detail?.previous)} class="task-inline">{ct('previous')}</button>{/if}
                {#if detail.next}<button disabled={busy} onclick={() => readObjective(task.groupTaskId,child.member.agentId,detail?.next)} class="task-inline">{ct('next')}</button>{/if}
              </p>
            {/if}
            {#if child.submissionError}<p class="task-error">{child.submissionError}</p>{/if}
            {#if child.deliveryError}<p class="task-error">{child.deliveryError}</p>{/if}
            {#if child.execution?.reason === 'agent_authentication_required'}
              <p class="task-error">{$t('commune.agentAuthenticationRequired')}</p>
            {/if}
            {#if !coverage}<p class="task-meta">{communeRuntimeLabel($locale, child.artifactCoverage)}</p>{/if}
            <ul class="task-entries">
              {#each child.artifacts as output (output.id)}
                <li class="task-artifact" data-protocol-output-kind={output.kind}>
                  <p>{ct('protocolArtifact')} · {communeRuntimeLabel($locale, output.kind)}{output.status ? ` · ${communeRuntimeLabel($locale, output.status)}` : ''} · {ct('unverified')}</p>
                  {#if output.name || output.uri}<p>{output.name} {output.uri}</p>{/if}
                  {#if output.preview}<pre class="task-output">{output.preview}</pre>{/if}
                  <p class="task-meta">{communeRuntimeLabel($locale, output.source)} · {ct('event')} {output.sequence}</p>
                  {#if readEvent && output.textCursor}<button disabled={busy} onclick={() => readOutput(output.id,output.textCursor!,child.member.workspaceId)} class="task-link">{ct('rawProtocol')}</button>{/if}
                  {#if protocolDetail && protocolOutput===output.id}
                    <pre class="task-output">{protocolDetail.text}</pre>
                    {#if protocolDetail.previousTextCursor}<button disabled={busy} onclick={() => readOutput(output.id,protocolDetail!.previousTextCursor!,child.member.workspaceId)} class="task-inline">{ct('previous')}</button>{/if}
                    {#if protocolDetail.textCursor}<button disabled={busy} onclick={() => readOutput(output.id,protocolDetail!.textCursor!,child.member.workspaceId)} class="task-link">{ct('next')}</button>{/if}
                  {/if}
                </li>
              {/each}
            </ul>
            {#if child.artifactsHasMore}<p class="task-meta">{ct('recentArtifacts')}</p>{/if}
          </li>
        {/each}
      </ul>
      {#if coverage}<p class="task-meta">{communeRuntimeLabel($locale, coverage)}</p>{/if}
      {#if cancel && task.children.some(child => ['prepared','queued','dispatching','running','waiting_permission','unknown'].includes(child.state))}<button disabled={busy} onclick={() => cancelTask(task.groupTaskId)} class="task-link">{task.cancellationRequested ? ct('queryCancel') : ct('cancelGroupTask')}</button>{/if}
      <p class="task-meta">{task.cancellationRequested ? ct('cancellationPending') : ct('individualConfirm')}</p>
      <details class="task-identities" data-testid="commune-task-identities">
        <summary><span class="task-disclosure" aria-hidden="true">›</span>{ct('recordDetails')}</summary>
        <dl>
          <div><dt>{ct('groupTask')}</dt><dd>{task.groupTaskId}</dd></div>
          {#each task.children as child (child.member.agentId)}
            <div>
              <dt>{members.find(member => member.id === child.member.agentId)?.name ?? child.member.agentId}</dt>
              <dd>
                <span>{ct('workspace')} {child.member.workspaceId ?? task.workspaceId ?? ct('unknown')}</span>
                <span>{ct('terminal')} {child.member.paneId}</span>
                <span>{ct('session')} {child.member.sessionId} · {ct('binding')} {child.member.generation}</span>
                {#if child.taskId}<span>{ct('task')} {child.taskId}</span>{/if}
              </dd>
            </div>
          {/each}
        </dl>
      </details>
    </article>
  {/each}
  {#if displayed.length}<p class="task-meta">{ct('recentDispatches')}</p>{/if}
</section>

<style>
  .rg-commune-group-tasks {
    display: grid; gap: 10px; min-width: 0; padding-top: 10px;
    border-top: 1px solid var(--rg-border); font-size: 13px; line-height: 1.45; overflow-wrap: anywhere;
  }
  .task-review { cursor: pointer; color: var(--rg-accent); font-weight: 600; }
  .task-composer, .task-results, .task-entries, .task-choice, .rg-commune-task { display: grid; gap: 8px; min-width: 0; }
  .task-composer { margin-top: 8px; }
  .task-mode { display: grid; gap: 4px; color: var(--rg-fg-muted); }
  ul { margin: 0; padding: 0; list-style: none; }
  p, pre { margin: 0; }
  .task-choice-label {
    display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px;
    min-height: 34px; padding: 4px 8px; border-radius: 7px; background: var(--rg-surface); cursor: pointer;
  }
  input[type="checkbox"] { accent-color: var(--rg-accent); }
  button, .task-select, .task-editor {
    box-sizing: border-box; min-width: 0; max-width: 100%; padding: 5px 9px;
    border: 1px solid var(--rg-border); border-radius: 7px;
    background: var(--rg-bg); color: var(--rg-fg); font: inherit;
  }
  button { justify-self: start; min-height: 32px; background: var(--rg-surface); cursor: pointer; }
  button:enabled:is(:hover, :active) { background: var(--rg-surface-2, var(--rg-bg)); }
  :is(button, select, textarea):disabled { opacity: .45; cursor: default; }
  :is(button, select, textarea, input, summary):focus-visible { outline: 2px solid var(--rg-accent); outline-offset: 2px; }
  .task-editor { width: 100%; resize: vertical; }
  .task-editor::placeholder { color: var(--rg-fg-muted); }
  .task-submit, .task-link, .task-inline { color: var(--rg-accent); }
  .task-inline { margin-inline-start: 8px; }
  .task-meta { color: color-mix(in srgb, var(--rg-fg) 76%, var(--rg-bg)); font-size: 12px; }
  .task-objective { color: var(--rg-fg); }
  .task-warning { color: var(--rg-ansi-yellow, #c99d55); }
  .task-error { color: var(--rg-ansi-red, #c77d6c); white-space: pre-wrap; }
  .rg-commune-task { padding: 10px; border: 1px solid var(--rg-border); border-radius: 9px; }
  .task-results > li, .task-artifact { display: grid; gap: 4px; min-width: 0; }
  .task-results > li { border-top: 1px solid var(--rg-border); padding-top: 8px; }
  .task-member { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; }
  .task-name { font-weight: 600; }
  .task-heading { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 4px 12px; }
  .task-heading time { font-variant-numeric: tabular-nums; }
  .task-member-source { margin-bottom: 4px; }
  .task-member :global(.rg-task-state) { font-size: 12px; line-height: 1.4; border-radius: 4px; }
  .task-member :global(.rg-task-state[data-state="reply_ended"]) { color: var(--rg-fg); }
  .task-identities { border-top: 1px solid var(--rg-border); font-size: 12px; }
  .task-identities > summary { display: flex; align-items: center; gap: 8px; min-height: 32px; box-sizing: border-box; padding: 7px 0; color: var(--rg-fg); cursor: pointer; list-style: none; }
  .task-identities > summary::-webkit-details-marker { display: none; }
  .task-disclosure { font-size: 18px; line-height: 1; }
  .task-identities[open] .task-disclosure { transform: rotate(90deg); }
  .task-identities dl, .task-identities dd { display: grid; gap: 4px; margin: 0; }
  .task-identities dl > div { display: grid; gap: 4px; padding-block: 6px; }
  .task-identities dt { font-weight: 600; }
  .task-identities dd { color: color-mix(in srgb, var(--rg-fg) 76%, var(--rg-bg)); font-family: monospace; user-select: text; }
  @container commune (min-width: 640px) {
    .task-results { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
  }
  @container commune (max-width: 600px) {
    .task-identities > summary { min-height: 44px; padding-block: 12px; }
  }
  .task-objective, .task-output { white-space: pre-wrap; overflow-wrap: anywhere; }
  .task-output, .task-artifact { padding: 8px; border: 1px solid var(--rg-border); border-radius: 7px; }
  @media (max-width: 600px) {
    .rg-commune-group-tasks :is(button, select, .task-choice-label, .task-review) { min-height: 44px; }
    .task-select, .task-editor { font-size: 16px; }
  }

  .compact{border-top:0;padding-top:0}
  .compact>details>summary{min-height:44px;display:flex;align-items:center;padding:8px 12px;box-sizing:border-box;border:1px solid var(--rg-accent);border-radius:5px;background:color-mix(in srgb,var(--rg-accent) 10%,var(--rg-surface));font-size:12px;font-weight:600}
  .compact :global(label:has(input[type=checkbox])){min-height:44px;gap:10px;flex-wrap:wrap}
  .compact :global(input[type=checkbox]){width:18px;height:18px;flex-shrink:0}
  .compact :global(select),.compact :global(button){min-height:44px;max-width:100%;white-space:normal}
  .compact :global(textarea){box-sizing:border-box;font-size:16px}
  .compact :global(button:focus-visible),.compact :global(summary:focus-visible){outline:2px solid var(--rg-accent);outline-offset:2px}
  .member-source{display:block}
</style>
