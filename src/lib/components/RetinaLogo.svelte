<script lang="ts">
  let {
    size = 44,
    framed = false,
  }: {
    size?: number;
    framed?: boolean;
  } = $props();
</script>

<span class="retina-mark" class:framed style="--mark-size: {size}px" aria-hidden="true">
  <svg width={size} height={size} viewBox="0 0 64 64" fill="none">
    <!-- Minimalist architectural Retina iris & precision optical lens aperture -->
    <circle
      cx="32"
      cy="32"
      r="20.5"
      stroke="currentColor"
      stroke-width="3.2"
      stroke-opacity="0.92"
    />
    <path
      d="M21 32C24 25.6 28.5 22.8 32 22.8C35.5 22.8 40 25.6 43 32"
      stroke="currentColor"
      stroke-width="2.6"
      stroke-linecap="round"
    />
    <path
      d="M22.5 34.5C25.5 39.2 29 41.2 32 41.2C35 41.2 38.5 39.2 41.5 34.5"
      stroke="currentColor"
      stroke-width="2.4"
      stroke-linecap="round"
      stroke-opacity="0.72"
    />
    <circle cx="32" cy="32" r="4.2" fill="var(--accent)" />
  </svg>
</span>

<style>
  .retina-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-primary);
    flex-shrink: 0;
  }

  .retina-mark.framed {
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
