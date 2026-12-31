<script>
  /**
   * Brand & function icons for top-level navigation tabs and section panels:
   * - aws_sso: AWS orange shield/key
   * - aws_monitor: AWS CloudWatch pulse monitor
   * - salesforce: Salesforce official cloud blue (#00A1E0)
   * - firebase: Firebase flame (#FFCA28 / #F57C00)
   * - qr: QR code matrix (#6366F1)
   * - ssm: SSM tunnel/terminal (#10B981)
   * - api_playground: API send/play arrow + endpoint nodes (#0284C7 -> #2563EB)
   * - reload / yaml: utility icons
   */
  let { type = "aws_sso", size = 18 } = $props();
</script>

<span class="brand-icon" style="width:{size}px;height:{size}px" aria-hidden="true">
  {#if type === "aws_sso"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="5" fill="#ED7100" />
      <path d="M12 4.5l6 2.6v4.6c0 3.7-2.6 6.9-6 7.8-3.4-.9-6-4.1-6-7.8V7.1l6-2.6z" fill="none" stroke="#fff" stroke-width="1.6" stroke-linejoin="round" />
      <circle cx="12" cy="11" r="1.7" fill="#fff" />
      <path d="M12 12.7v2.6" stroke="#fff" stroke-width="1.6" stroke-linecap="round" />
    </svg>
  {:else if type === "aws_monitor"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="5" fill="#E7157B" />
      <path d="M4.5 13.5h3l2.2-5.5 3.3 8.8 2.2-5 1.5 1.7h2.8" fill="none" stroke="rgba(255,255,255,0.32)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
      <path class="monitor-pulse-line" d="M4.5 13.5h3l2.2-5.5 3.3 8.8 2.2-5 1.5 1.7h2.8" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {:else if type === "ssm"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="5" fill="#059669" />
      <path d="M6.5 9l4 3-4 3M12 15h5.5" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  {:else if type === "salesforce"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="5" fill="#00A1E0" />
      <path
        d="M9.8 7.5a3.7 3.7 0 0 1 6.7 1.3 2.8 2.8 0 0 1 3 2.8 2.9 2.9 0 0 1-2.9 2.9H16a2.3 2.3 0 0 1-2.2 1.7 2.3 2.3 0 0 1-1.6-.7 2.7 2.7 0 0 1-4.5-1A2.7 2.7 0 0 1 5.2 12a2.8 2.8 0 0 1 2.7-2.8c.3 0 .6 0 .8.1.3-.8.6-1.3 1.1-1.8z"
        fill="#fff"
      />
    </svg>
  {:else if type === "firebase"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="5" fill="#F57C00" />
      <path d="M7.2 17.4L9 5.8c.1-.5.8-.7 1.1-.2l2.1 4 2.4-2.2c.4-.4 1-.2 1.1.3l1.1 9.7-4.8 2.7-4.8-2.7z" fill="#FFCA28" stroke="#fff" stroke-width="1.1" stroke-linejoin="round" />
    </svg>
  {:else if type === "qr"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect width="24" height="24" rx="5" fill="#4F46E5" />
      <rect x="5.5" y="5.5" width="5" height="5" rx="0.8" fill="none" stroke="#fff" stroke-width="1.5" />
      <rect x="13.5" y="5.5" width="5" height="5" rx="0.8" fill="none" stroke="#fff" stroke-width="1.5" />
      <rect x="5.5" y="13.5" width="5" height="5" rx="0.8" fill="none" stroke="#fff" stroke-width="1.5" />
      <path d="M13.5 13.5h2v2h-2zM16.5 13.5h2v2h-2zM13.5 16.5h2v2h-2zM16.5 16.5h2v2h-2z" fill="#fff" />
    </svg>
  {:else if type === "api_playground"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <defs>
        <linearGradient id="pgBrandGrad" x1="0" y1="0" x2="24" y2="24" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stop-color="#06B6D4" />
          <stop offset="100%" stop-color="#2563EB" />
        </linearGradient>
      </defs>
      <rect width="24" height="24" rx="5" fill="url(#pgBrandGrad)" />
      <!-- API bracket pair -->
      <path d="M7.5 6.8C6 6.8 5.5 7.6 5.5 8.8v1.6c0 .9-.4 1.4-1.1 1.6.7.2 1.1.7 1.1 1.6v1.6c0 1.2.5 2 2 2" fill="none" stroke="rgba(255,255,255,0.82)" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
      <path d="M16.5 6.8c1.5 0 2 .8 2 2v1.6c0 .9.4 1.4 1.1 1.6-.7.2-1.1.7-1.1 1.6v1.6c0 1.2-.5 2-2 2" fill="none" stroke="rgba(255,255,255,0.82)" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
      <!-- Expressive send / play triangle -->
      <path d="M10.1 8.4l5.4 3.6-5.4 3.6V8.4z" fill="#fff" />
    </svg>
  {:else if type === "reload"}
    <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="M21 12a9 9 0 1 1-2.64-6.36" />
      <path d="M21 3v6h-6" />
    </svg>
  {:else if type === "yaml"}
    <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="M8 5a2 2 0 0 0-2 2v3a2 2 0 0 1-2 2 2 2 0 0 1 2 2v3a2 2 0 0 0 2 2" />
      <path d="M16 5a2 2 0 0 1 2 2v3a2 2 0 0 0 2 2 2 2 0 0 0-2 2v3a2 2 0 0 1-2 2" />
    </svg>
  {/if}
</span>

<style>
  .brand-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .brand-icon svg {
    display: block;
  }
  .monitor-pulse-line {
    stroke-dasharray: 12 24;
    stroke-dashoffset: 36;
    animation: monitorPulseSweep 1.8s linear infinite;
  }
  @keyframes monitorPulseSweep {
    to {
      stroke-dashoffset: 0;
    }
  }
</style>
