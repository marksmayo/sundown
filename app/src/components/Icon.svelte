<script lang="ts" module>
  export type IconName =
    | 'logo'
    | 'pause'
    | 'play'
    | 'sliders'
    | 'bolt'
    | 'sun'
    | 'moon'
    | 'sunset'
    | 'candle'
    | 'navigate'
    | 'minus'
    | 'plus'
    | 'check'
    | 'back'
    | 'crosshair'
    | 'close'
    | 'warning';
</script>

<script lang="ts">
  let { name, size = 14, stroke = 'currentColor', label }: { name: IconName; size?: number; stroke?: string; label?: string } = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke={stroke}
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  role={label ? 'img' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}
  data-icon={name}
>
  {#if name === 'logo'}
    <path d="M4 15a8 8 0 0 1 16 0" fill={stroke} stroke="none" />
    <path d="M2 18h20" />
  {:else if name === 'pause'}
    <circle cx="12" cy="12" r="9" />
    <path d="M10 9v6M14 9v6" />
  {:else if name === 'play'}
    <circle cx="12" cy="12" r="9" />
    <path d="M10 8.5l5 3.5-5 3.5z" />
  {:else if name === 'sliders'}
    <path d="M4 7h10M18 7h2M4 17h4M12 17h8" />
    <circle cx="16" cy="7" r="2" />
    <circle cx="10" cy="17" r="2" />
  {:else if name === 'bolt'}
    <path d="M13 3L5 14h6l-1 7 8-11h-6z" />
  {:else if name === 'sun'}
    <circle cx="12" cy="12" r="3.5" />
    <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4" />
  {:else if name === 'moon'}
    <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" />
  {:else if name === 'sunset'}
    <path d="M7 16a5 5 0 0 1 10 0" />
    <path d="M3 19h18M12 4v3M5.5 9.5l1.5 1.5M18.5 9.5L17 11" />
  {:else if name === 'candle'}
    <path d="M12 3c1.6 2 2 3.2 2 4.2a2 2 0 0 1-4 0c0-1 .4-2.2 2-4.2z" />
    <rect x="9" y="11" width="6" height="10" rx="1.5" />
  {:else if name === 'navigate'}
    <path d="M21 3L3 10.5l7.5 3 3 7.5z" />
  {:else if name === 'minus'}
    <path d="M5 12h14" />
  {:else if name === 'plus'}
    <path d="M12 5v14M5 12h14" />
  {:else if name === 'check'}
    <path d="M5 12.5l4.5 4.5L19 7.5" />
  {:else if name === 'back'}
    <path d="M19 12H5M11 6l-6 6 6 6" />
  {:else if name === 'crosshair'}
    <circle cx="12" cy="12" r="7" />
    <circle cx="12" cy="12" r="2" />
    <path d="M12 2v3M12 19v3M2 12h3M19 12h3" />
  {:else if name === 'close'}
    <path d="M6 6l12 12M18 6L6 18" />
  {:else}
    <path d="M12 3l10 18H2z" />
    <path d="M12 10v5M12 18h.01" />
  {/if}
</svg>

<style>
  .icon {
    flex: none;
    display: block;
  }
</style>
