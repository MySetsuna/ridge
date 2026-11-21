<script lang="ts">
  // archive/spa/src/lib/components/PaneRepoSwitcher.svelte
  //
  // Sibling-left of `PaneGitPill` — only renders when the pane reports
  // multiple explicitly-owned repositories. Pane Git ownership itself is
  // resolved from the cwd's ancestor root, never from descendants.
  //
  // Click → dropdown lists each repo's basename (full path in tooltip);
  // pick → `setPaneSelectedRepo(paneId, repoRoot)` rewires the pill
  // pair to that repo's data.

  import { onMount, onDestroy } from 'svelte';
  import { t } from '$lib/i18n';
  import { Folder, ChevronDown, Check } from 'lucide-svelte';
  import {
    paneGitStatusStore,
    setPaneSelectedRepo,
    type PaneGitInfo,
  } from '$lib/stores/paneGitStatus';
  import { portal } from '$lib/actions/portal';

  interface Props {
    paneId: string;
  }
  let { paneId }: Props = $props();

  const info = $derived<PaneGitInfo | null>($paneGitStatusStore[paneId] ?? null);
  const repos = $derived(info?.availableRepos ?? []);

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let triggerBtn: HTMLButtonElement | undefined = $state();
  let popupStyle = $state('');

  function basename(path: string): string {
    const parts = path.split(/[\\/]/).filter(Boolean);
    return parts[parts.length - 1] || path;
  }

  function pick(repoRoot: string): void {
    void setPaneSelectedRepo(paneId, repoRoot);
    open = false;
  }

  function onGlobalMousedown(e: MouseEvent): void {
    if (!open) return;
    const t = e.target as HTMLElement | null;
    if (!t) return;
    if (root && root.contains(t)) return;
    // Portaled popup lives under <body>, so root.contains() misses it.
    if (t.closest(`[data-rg-portal-id="reposwitcher_${paneId}"]`)) return;
    open = false;
  }
  function onGlobalKeydown(e: KeyboardEvent): void {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      open = false;
    }
  }
  onMount(() => {
    document.addEventListener('mousedown', onGlobalMousedown, true);
    document.addEventListener('keydown', onGlobalKeydown);
  });
  onDestroy(() => {
    document.removeEventListener('mousedown', onGlobalMousedown, true);
    document.removeEventListener('keydown', onGlobalKeydown);
  });
</script>

<!-- Hide entirely unless the pane has multiple discoverable repos —
     single-repo case shows the branch pill alone, no clutter. -->
{#if info && repos.length > 1}
  <div class="relative" bind:this={root}>
    <button
      type="button"
      class="flex items-center gap-1 h-5 px-1.5 rounded-full text-[10px] bg-[var(--rg-surface)]/60 text-[var(--rg-fg-muted)] border border-[var(--rg-border)] hover:bg-[var(--rg-surface)] hover:text-[var(--rg-fg)] transition-colors max-w-[140px]
        {open ? 'bg-[var(--rg-surface)] text-[var(--rg-fg)]' : ''}"
      title={$t('workspace.repoSwitcherTitle', { count: String(repos.length), root: info.repoRoot })}
      bind:this={triggerBtn}
      onclick={() => {
        if (open) { open = false; return; }
        if (triggerBtn) {
          const r = triggerBtn.getBoundingClientRect();
          popupStyle = `top:${r.bottom + 4}px;left:${r.left}px`;
        }
        open = true;
      }}
    >
      <Folder class="h-3 w-3 shrink-0" />
      <span class="truncate">{basename(info.repoRoot)}</span>
      <ChevronDown class="h-2.5 w-2.5 shrink-0 opacity-70" />
    </button>

    {#if open}
      <div
        use:portal={{ id: `reposwitcher_${paneId}` }}
        style={popupStyle}
        class="rg-popup min-w-[180px] max-w-[320px] overflow-hidden"
        role="menu"
      >
        {#each repos as repo (repo)}
          {@const isCurrent = repo === info.repoRoot}
          <button
            type="button"
            role="menuitem"
            class="w-full flex items-center gap-1.5 px-3 h-7 text-[11px] text-left hover:bg-[var(--rg-surface)] transition-colors"
            title={repo}
            onclick={() => pick(repo)}
          >
            {#if isCurrent}
              <Check class="h-3 w-3 text-[var(--rg-accent)] shrink-0" />
            {:else}
              <span class="w-3 shrink-0"></span>
            {/if}
            <Folder class="h-3 w-3 shrink-0 text-[var(--rg-fg-muted)]" />
            <span class="truncate flex-1 {isCurrent ? 'text-[var(--rg-accent)]' : 'text-[var(--rg-fg)]'}">
              {basename(repo)}
            </span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}
