<script lang="ts">
  let {
    size = 44,
    framed = false,
  }: {
    size?: number;
    framed?: boolean;
  } = $props();
</script>

<span class="gateway-mark" class:framed style="--mark-size: {size}px" aria-hidden="true">
  <svg width={size} height={size} viewBox="0 0 64 64" fill="none">
    <!-- Minimalist architectural GATEWAY portal arch + threshold line + accent nexus node -->
    <path
      d="M18 50V30C18 20.6 24.3 14.5 32 14.5C39.7 14.5 46 20.6 46 30V50"
      stroke="currentColor"
      stroke-width="3.6"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <path
      d="M25.5 50V31.5C25.5 26.8 28.4 23.8 32 23.8C35.6 23.8 38.5 26.8 38.5 31.5V50"
      stroke="currentColor"
      stroke-width="2.6"
      stroke-linecap="round"
      stroke-opacity="0.72"
    />
    <path
      d="M14 50H50"
      stroke="currentColor"
      stroke-width="3.0"
      stroke-linecap="round"
      stroke-opacity="0.9"
    />
    <circle cx="32" cy="34.5" r="3.4" fill="var(--accent)" />
  </svg>
</span>

<style>
  .gateway-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-primary);
    flex-shrink: 0;
  }

  .gateway-mark.framed {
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
