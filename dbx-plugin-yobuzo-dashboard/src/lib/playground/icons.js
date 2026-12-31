export const APP_META = {
  YOBUZO_APP: { label: "YOBUZO APP", short: "APP", color: "#2563eb", icon: "📱" },
  YOBUZO_PLUS: { label: "YOBUZO PLUS", short: "PLUS", color: "#7c3aed", icon: "🚕" },
  YOBUZO_ADMIN: { label: "YOBUZO ADMIN", short: "ADMIN", color: "#0891b2", icon: "🛠" },
  YOBUZO_DESK: { label: "YOBUZO DESK", short: "DESK", color: "#059669", icon: "🖥" },
  YOBUZO_USER: { label: "YOBUZO USER", short: "USER", color: "#d97706", icon: "👤" },
  YOBUZO_AWS: { label: "YOBUZO AWS", short: "AWS", color: "#ea580c", icon: "☁" },
  YOBUZO_SF: { label: "Salesforce", short: "SF", color: "#0284c7", icon: "⚡" },
  UNMAPPED: { label: "未映射 / Direct", short: "API", color: "#64748b", icon: "🔌" },
};

export function getAppMeta(app) {
  return (
    APP_META[app] || {
      label: app || "API",
      short: String(app || "API").slice(0, 6),
      color: "#64748b",
      icon: "📦",
    }
  );
}

export function getMethodColor(method) {
  switch (String(method || "").toUpperCase()) {
    case "GET":
      return "#10b981";
    case "POST":
      return "#3b82f6";
    case "PUT":
      return "#f59e0b";
    case "PATCH":
      return "#8b5cf6";
    case "DELETE":
      return "#ef4444";
    default:
      return "#64748b";
  }
}

export function getRouteBadges(route) {
  if (!route) return [];
  const badges = [];
  if (route.mutatesData) {
    const ops = Array.isArray(route.mutationOps) && route.mutationOps.length > 0
      ? route.mutationOps.join("/")
      : "WRITE";
    badges.push({ key: "mutate", icon: "✏", label: ops, tone: "warn", title: `数据变更: ${ops}` });
  }
  if (route.sendsEmail) {
    badges.push({ key: "email", icon: "✉", label: "Mail", tone: "info", title: "发送邮件" });
  }
  if (route.sendsPush) {
    badges.push({ key: "push", icon: "🔔", label: "Push", tone: "purple", title: "发送 FCM 推送" });
  }
  if (Array.isArray(route.lambdaSummaries) && route.lambdaSummaries.length > 0) {
    badges.push({ key: "lambda", icon: "λ", label: "Lambda", tone: "orange", title: "关联 AWS Lambda" });
  }
  const awsOps = Array.isArray(route.awsOps) ? route.awsOps : [];
  const awsText = JSON.stringify(awsOps).toLowerCase();
  if (awsText.includes("sqs")) {
    badges.push({ key: "sqs", icon: "📨", label: "SQS", tone: "orange", title: "关联 SQS" });
  }
  if (awsText.includes("glue")) {
    badges.push({ key: "glue", icon: "⚙", label: "Glue", tone: "orange", title: "关联 AWS Glue" });
  }
  if (awsText.includes("s3")) {
    badges.push({ key: "s3", icon: "🪣", label: "S3", tone: "orange", title: "关联 S3" });
  }
  if (Array.isArray(route.salesforceCalls) && route.salesforceCalls.length > 0) {
    badges.push({ key: "sf", icon: "⚡", label: "SF", tone: "sky", title: "关联 Salesforce" });
  }
  return badges;
}
