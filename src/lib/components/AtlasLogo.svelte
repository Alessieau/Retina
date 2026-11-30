<script lang="ts">
  let {
    size = 44,
    framed = false,
  }: {
    size?: number;
    framed?: boolean;
  } = $props();
</script>

<span class="atlas-mark" class:framed style="--mark-size: {size}px" aria-hidden="true">
  <svg width={size} height={size} viewBox="0 0 64 64" fill="none">
    <!-- Pure architectural continuous arch + subtle cardinal horizon -->
    <path
      d="M15.5 49.5L30.2 14.5C30.9 12.8 33.1 12.8 33.8 14.5L48.5 49.5"
      stroke="currentColor"
      stroke-width="3.6"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <path
      d="M21.5 39.5C27.5 35.8 36.5 35.8 42.5 39.5"
      stroke="currentColor"
      stroke-width="3.1"
      stroke-linecap="round"
    />
    <!-- Subtle single cardinal apex dot -->
    <circle cx="32" cy="11.5" r="2.2" fill="var(--accent)" />
  </svg>
</span>

<style>
  .atlas-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-primary);
    flex-shrink: 0;
  }

  .atlas-mark.framed {
    width: calc(var(--mark-size) + 18px);
    height: calc(var(--mark-size) + 18px);
    border-radius: 18px;
    background: var(--glass-pill);
    backdrop-filter: blur(22px) saturate(170%);
    -webkit-backdrop-filter: blur(22px) saturate(170%);
    border: 1px solid var(--glass-border);
    box-shadow: var(--shadow-card);
  }
</style>
