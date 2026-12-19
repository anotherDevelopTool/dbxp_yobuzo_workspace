<script>
  import { tick, untrack } from "svelte";
  import { useSvelteFlow } from "@xyflow/svelte";

  let {
    fitKey = 0,
    nodeCount = 0,
    padding = 0.18,
    maxZoom = 1.15,
    duration = 200,
  } = $props();

  const { fitView } = useSvelteFlow();

  $effect(() => {
    const k = fitKey;
    if (!k) return;
    const count = untrack(() => nodeCount);
    if (!count) return;

    let cancelled = false;
    (async () => {
      await tick();
      requestAnimationFrame(() => {
        if (cancelled) return;
        setTimeout(() => {
          if (cancelled) return;
          fitView({ padding, maxZoom, duration });
        }, 40);
      });
    })();

    return () => {
      cancelled = true;
    };
  });
</script>
