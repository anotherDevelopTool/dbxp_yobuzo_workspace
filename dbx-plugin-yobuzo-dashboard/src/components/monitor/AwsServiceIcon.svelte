<script>
  /**
   * AWS official architecture palette & service iconography:
   * - Compute (ECS / EC2 / Lambda): #ED7100
   * - Database (RDS): #3B48CC
   * - Management & Governance (CloudWatch Logs / Metrics): #E7157B
   * - Prometheus (JVM): #E6522C
   */
  let { type = "ecs", size = 18 } = $props();
</script>

<span class="aws-icon-badge" style="width:{size}px;height:{size}px" aria-hidden="true">
  {#if type === "ecs"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#ED7100" />
      <path d="M12 4.5L18.5 8.2v7.6L12 19.5l-6.5-3.7V8.2L12 4.5z" fill="none" stroke="#fff" stroke-width="1.6" stroke-linejoin="round" />
      <path d="M12 4.5v15M5.5 8.2L12 12l6.5-3.8" fill="none" stroke="#fff" stroke-width="1.4" stroke-linejoin="round" />
    </svg>
  {:else if type === "rds"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#3B48CC" />
      <ellipse cx="12" cy="7.5" rx="5.8" ry="2.2" fill="none" stroke="#fff" stroke-width="1.5" />
      <path d="M6.2 7.5v9c0 1.2 2.6 2.2 5.8 2.2s5.8-1 5.8-2.2v-9" fill="none" stroke="#fff" stroke-width="1.5" />
      <path d="M6.2 12c0 1.2 2.6 2.2 5.8 2.2s5.8-1 5.8-2.2" fill="none" stroke="#fff" stroke-width="1.3" />
    </svg>
  {:else if type === "ec2"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#ED7100" />
      <rect x="7" y="7" width="10" height="10" rx="1.4" fill="none" stroke="#fff" stroke-width="1.6" />
      <path d="M9.5 4.2v2.8M14.5 4.2v2.8M9.5 17v2.8M14.5 17v2.8M4.2 9.5H7M4.2 14.5H7M17 9.5h2.8M17 14.5h2.8" stroke="#fff" stroke-width="1.5" stroke-linecap="round" />
    </svg>
  {:else if type === "lambda"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#ED7100" />
      <path d="M7 18.5l4.4-8.2L9.3 5.5H7.2M10.2 5.5l5.5 13h2.3" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {:else if type === "logs"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#E7157B" />
      <path d="M5.5 7.5h8.5M5.5 11.5h6.5M5.5 15.5h5" stroke="#fff" stroke-width="1.6" stroke-linecap="round" />
      <circle cx="15.5" cy="14" r="3" fill="none" stroke="#fff" stroke-width="1.5" />
      <path d="M17.8 16.3L20 18.5" stroke="#fff" stroke-width="1.6" stroke-linecap="round" />
    </svg>
  {:else if type === "api_latency"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#E7157B" />
      <path d="M4.5 13.5h3.2l2.2-5.5 3.4 9 2.3-5.2 1.4 1.7h2.5" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {:else if type === "jvm"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#E6522C" />
      <circle cx="12" cy="10.5" r="4.5" fill="none" stroke="#fff" stroke-width="1.6" />
      <path d="M12 7.5v3l2 1.5M8 18h8M9.5 15.6h5" stroke="#fff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {:else}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="4" fill="#E7157B" />
      <path d="M5.5 16.5l4-5 3.5 3 5.5-7" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {/if}
</span>

<style>
  .aws-icon-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .aws-icon-badge svg {
    display: block;
  }
</style>
