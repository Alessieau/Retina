<script lang="ts">
  let {
    size = 32,
    framed = false,
  }: {
    size?: number;
    framed?: boolean;
  } = $props();
</script>

<span class="gateway-mark" class:framed style="--mark-size: {size}px" aria-hidden="true">
  <svg width={size} height={size} viewBox="0 0 64 64" fill="none">
    <!-- Sculptural GATEWAY Portal Arch + Asymmetric G-Threshold & Focal Dot -->
    <path
      d="M16.5 49V29C16.5 20.44 23.44 13.5 32 13.5C40.56 13.5 47.5 20.44 47.5 29V33.2H31"
      stroke="currentColor"
      stroke-width="6.2"
      stroke-linecap="butt"
      stroke-linejoin="miter"
    />
    <path
      d="M47.5 41.5V49"
      stroke="currentColor"
      stroke-width="6.2"
      stroke-linecap="butt"
    />
    <circle cx="31" cy="36.2" r="3.4" fill="var(--accent)" />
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
    width: calc(var(--mark-size) + 14px);
    height: calc(var(--mark-size) + 14px);
    border-radius: 14px;
    background: #0b0b0c;
    color: #f8f8f7;
    box-shadow: 0 8px 22px rgba(0, 0, 0, 0.14);
  }
</style>
