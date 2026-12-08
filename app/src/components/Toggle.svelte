<script lang="ts">
  let { checked, label, onchange }: { checked: boolean; label: string; onchange: (value: boolean) => void } = $props();
</script>

<button
  type="button"
  class="toggle"
  class:on={checked}
  role="switch"
  aria-checked={checked}
  aria-label={label}
  onclick={() => onchange(!checked)}
>
  <span class="knob"></span>
</button>

<style>
  .toggle {
    position: relative;
    width: 28px;
    height: 16px;
    border-radius: 999px;
    border: none;
    padding: 0;
    background: #e3dcd7;
    transition: background 150ms;
    flex: none;
  }
  .toggle.on {
    background: var(--rust);
  }
  .knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.2);
    transition: transform 150ms;
  }
  .on .knob {
    transform: translateX(12px);
  }
</style>
