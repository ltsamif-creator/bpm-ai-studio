import type { CSSProperties, ReactNode, SVGProps } from 'react';

export interface IconProps {
  size?: number;
  className?: string;
  strokeWidth?: number;
  style?: CSSProperties;
}

function Svg({
  size = 18,
  className,
  strokeWidth = 1.8,
  style,
  children,
  viewBox = '0 0 24 24',
  ...rest
}: IconProps & { children: ReactNode } & SVGProps<SVGSVGElement>) {
  return (
    <svg
      width={size}
      height={size}
      viewBox={viewBox}
      fill="none"
      stroke="currentColor"
      strokeWidth={strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      style={style}
      aria-hidden="true"
      {...rest}
    >
      {children}
    </svg>
  );
}

export function LogoIcon({ size = 34 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 40 40" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="bpm-logo-grad" x1="0" y1="0" x2="40" y2="40" gradientUnits="userSpaceOnUse">
          <stop stopColor="#6366f1" />
          <stop offset="1" stopColor="#4338ca" />
        </linearGradient>
      </defs>
      <rect width="40" height="40" rx="11" fill="url(#bpm-logo-grad)" />
      <circle cx="12" cy="20" r="4.2" fill="#ffffff" />
      <rect x="18" y="14.5" width="10" height="11" rx="3" fill="#ffffff" fillOpacity="0.92" />
      <path d="M16 20h2.2M28 20h0" stroke="#ffffff" strokeWidth="1.6" strokeLinecap="round" />
      <circle cx="32" cy="20" r="0.2" fill="#fff" />
      <path d="M9.5 13.5 6 9M30.5 26.5 34 31" stroke="#c7d2fe" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

export function PlusIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 5v14M5 12h14" />
    </Svg>
  );
}

export function UndoIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M9 14 4 9l5-5" />
      <path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
    </Svg>
  );
}

export function RedoIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="m15 14 5-5-5-5" />
      <path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13" />
    </Svg>
  );
}

export function UploadIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 16V4m0 0L7.5 8.5M12 4l4.5 4.5" />
      <path d="M4 16.5v1.8A2.7 2.7 0 0 0 6.7 21h10.6a2.7 2.7 0 0 0 2.7-2.7v-1.8" />
    </Svg>
  );
}

export function DownloadIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 4v12m0 0 4.5-4.5M12 16l-4.5-4.5" />
      <path d="M4 17.5v1A2.5 2.5 0 0 0 6.5 21h11a2.5 2.5 0 0 0 2.5-2.5v-1" />
    </Svg>
  );
}

export function CheckCircleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="m8.5 12.2 2.4 2.4 4.6-5" />
    </Svg>
  );
}

export function SparklesIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 3.5 13.6 8 18 9.6l-4.4 1.6L12 15.6l-1.6-4.4L6 9.6 10.4 8 12 3.5Z" />
      <path d="M18.5 14.5l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8.8-2.2Z" />
      <path d="M5.2 15.2l.6 1.6 1.6.6-1.6.6-.6 1.6-.6-1.6-1.6-.6 1.6-.6.6-1.6Z" />
    </Svg>
  );
}

export function BookIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15.5H6.5A2.5 2.5 0 0 0 4 21V5.5Z" />
      <path d="M4 18.5A2.5 2.5 0 0 1 6.5 16H20" />
      <path d="M8.5 7.5h7M8.5 11h5" />
    </Svg>
  );
}

export function XIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M6 6l12 12M18 6 6 18" />
    </Svg>
  );
}

export function SearchIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="11" cy="11" r="6.5" />
      <path d="m16 16 4.5 4.5" />
    </Svg>
  );
}

export function CopyIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="8.5" y="8.5" width="11" height="11" rx="2.5" />
      <path d="M15.5 8.5v-1A2.5 2.5 0 0 0 13 5H6.5A2.5 2.5 0 0 0 4 7.5V14a2.5 2.5 0 0 0 2.5 2.5h1.5" />
    </Svg>
  );
}

export function TrashIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4.5 7h15M9.5 7V5.2A1.2 1.2 0 0 1 10.7 4h2.6a1.2 1.2 0 0 1 1.2 1.2V7" />
      <path d="m6.5 7 .8 11.1A2 2 0 0 0 9.3 20h5.4a2 2 0 0 0 2-1.9L17.5 7" />
      <path d="M10.2 10.5v5.5M13.8 10.5v5.5" />
    </Svg>
  );
}

export function DuplicateIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="8.5" y="8.5" width="11" height="11" rx="2.5" />
      <path d="M15.5 8.5v-1A2.5 2.5 0 0 0 13 5H6.5A2.5 2.5 0 0 0 4 7.5V14a2.5 2.5 0 0 0 2.5 2.5h1.5" />
      <path d="M14 11.8v4.4M11.8 14h4.4" />
    </Svg>
  );
}

export function CursorIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="m5.5 4 4.6 14.5 2.6-5.6 5.8-2.3L5.5 4Z" />
    </Svg>
  );
}

export function HandIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M8.2 12V6.6a1.4 1.4 0 0 1 2.8 0V11" />
      <path d="M11 10.5V5.4a1.4 1.4 0 0 1 2.8 0v5.1" />
      <path d="M13.8 10.8V6.8a1.4 1.4 0 0 1 2.8 0v6.6" />
      <path d="M16.6 11.5v-.2a1.4 1.4 0 0 1 2.8 0v3.4c0 3.6-2.4 6-6 6h-.8c-1.9 0-3.2-.8-4.3-2.3l-3.2-4.2a1.45 1.45 0 0 1 2.2-1.9l1.1 1" />
    </Svg>
  );
}

export function ConnectIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="5.5" cy="17.5" r="2.5" />
      <circle cx="18.5" cy="6.5" r="2.5" />
      <path d="M7.5 15.5c1.5-4 4.5-6.5 8.7-7.7" />
      <path d="m13 6.8 3.2-1.5 1.3 3.3" />
    </Svg>
  );
}

export function ZoomInIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="11" cy="11" r="6.5" />
      <path d="M11 8.3v5.4M8.3 11h5.4M16 16l4.5 4.5" />
    </Svg>
  );
}

export function ZoomOutIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="11" cy="11" r="6.5" />
      <path d="M8.3 11h5.4M16 16l4.5 4.5" />
    </Svg>
  );
}

export function FitIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 9V5.8A1.8 1.8 0 0 1 5.8 4H9M15 4h3.2A1.8 1.8 0 0 1 20 5.8V9M20 15v3.2a1.8 1.8 0 0 1-1.8 1.8H15M9 20H5.8A1.8 1.8 0 0 1 4 18.2V15" />
    </Svg>
  );
}

export function ChevronDownIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="m6 9 6 6 6-6" />
    </Svg>
  );
}

export function ChevronRightIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="m9 6 6 6-6 6" />
    </Svg>
  );
}

export function AlertCircleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 7.5v5.2M12 16.2v.2" />
    </Svg>
  );
}

export function AlertTriangleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M10.3 4.6 2.9 17.2A2 2 0 0 0 4.6 20h14.8a2 2 0 0 0 1.7-2.8L13.7 4.6a2 2 0 0 0-3.4 0Z" />
      <path d="M12 9v4.2M12 16.4v.2" />
    </Svg>
  );
}

export function InfoIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 11v5M12 7.8v.2" />
    </Svg>
  );
}

export function CheckIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="m5 12.5 4.5 4.5L19 7" />
    </Svg>
  );
}

export function ArrowRightIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 12h15M13 6l6 6-6 6" />
    </Svg>
  );
}

export function ArrowLeftIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M20 12H5M11 6l-6 6 6 6" />
    </Svg>
  );
}

export function LightbulbIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M9 18h6M10 21h4" />
      <path d="M8.2 14.5a6 6 0 1 1 7.6 0c-.7.6-1.1 1.5-1.1 2.5H9.3c0-1-.4-1.9-1.1-2.5Z" />
    </Svg>
  );
}

export function HelpIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M9.5 9.4a2.6 2.6 0 0 1 5 .9c0 1.7-2.5 2-2.5 3.4" />
      <path d="M12 16.8v.2" />
    </Svg>
  );
}

export function TargetIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <circle cx="12" cy="12" r="4.5" />
      <circle cx="12" cy="12" r="0.8" fill="currentColor" />
    </Svg>
  );
}

export function LayersIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="m12 3 8.5 4.5L12 12 3.5 7.5 12 3Z" />
      <path d="m4 12 8 4.3 8-4.3M4 16.3 12 20.6l8-4.3" />
    </Svg>
  );
}

export function FileTextIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M7 3.5h6.5L18.5 8v11a1.5 1.5 0 0 1-1.5 1.5H7A1.5 1.5 0 0 1 5.5 19V5A1.5 1.5 0 0 1 7 3.5Z" />
      <path d="M13.5 3.5V8h5M8.5 12h7M8.5 15.5h5" />
    </Svg>
  );
}

export function CopyCheckIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="m9 12.5 2.2 2.2 4.3-4.7" />
      <circle cx="12" cy="12" r="8.5" />
    </Svg>
  );
}

export function RefreshIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M19.5 11a7.5 7.5 0 0 0-13.4-4.2L4 9" />
      <path d="M4 4.5V9h4.5" />
      <path d="M4.5 13a7.5 7.5 0 0 0 13.4 4.2L20 15" />
      <path d="M20 19.5V15h-4.5" />
    </Svg>
  );
}

export function BuildingIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4.5 20.5V5.2A1.2 1.2 0 0 1 5.7 4h7.6a1.2 1.2 0 0 1 1.2 1.2v15.3" />
      <path d="M14.5 10h3.8a1.2 1.2 0 0 1 1.2 1.2v9.3M3 20.5h18" />
      <path d="M8 7.8h1.2M10.8 7.8H12M8 11h1.2M10.8 11H12M8 14.2h1.2M10.8 14.2H12M17 13.5h.2M17 16.8h.2" />
    </Svg>
  );
}

export function SitemapIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="9" y="3.5" width="6" height="4.5" rx="1.2" />
      <rect x="3" y="16" width="6" height="4.5" rx="1.2" />
      <rect x="15" y="16" width="6" height="4.5" rx="1.2" />
      <path d="M12 8v4M6 16v-2.2h12V16" />
    </Svg>
  );
}

export function CalculatorIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="5" y="3" width="14" height="18" rx="2.2" />
      <path d="M8.2 7.2h7.6v2.4H8.2zM8.5 13h.2M12 13h.2M15.5 13h.2M8.5 16.6h.2M12 16.6h.2M15.5 16.6h.2" />
    </Svg>
  );
}

export function BoxIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="4" y="3" width="16" height="18" rx="2.5" strokeWidth="2" />
      <path d="M4 9h16M4 13.5h10" strokeWidth="2" strokeLinecap="round" />
      <rect x="17" y="4" width="2" height="2" fill="#10b981" />
      <rect x="17" y="16" width="2" height="2" fill="#10b981" />
    </Svg>
  );
}

export function FolderIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M3.5 7.2A1.7 1.7 0 0 1 5.2 5.5h4l2 2.2h7.6a1.7 1.7 0 0 1 1.7 1.7v7.9a1.7 1.7 0 0 1-1.7 1.7H5.2a1.7 1.7 0 0 1-1.7-1.7V7.2Z" />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/*  Палитра: компактные BPMN-иконки                                    */
/* ------------------------------------------------------------------ */

export function PaletteIcon({ type, size = 28 }: { type: string; size?: number }) {
  const common = {
    width: size,
    height: size,
    viewBox: '0 0 32 32',
    fill: 'none' as const,
    'aria-hidden': true as const,
  };

  switch (type) {
    case 'startEvent':
      return (
        <svg {...common}>
          <circle cx="16" cy="16" r="10" fill="#ecfdf5" stroke="#059669" strokeWidth="2" />
        </svg>
      );
    case 'endEvent':
      return (
        <svg {...common}>
          <circle cx="16" cy="16" r="10" fill="#fef2f2" stroke="#dc2626" strokeWidth="3.2" />
        </svg>
      );
    case 'intermediateEvent':
      return (
        <svg {...common}>
          <circle cx="16" cy="16" r="10" fill="#fffbeb" stroke="#d97706" strokeWidth="1.8" />
          <circle cx="16" cy="16" r="6.5" fill="none" stroke="#d97706" strokeWidth="1.5" />
        </svg>
      );
    case 'boundaryEvent':
      return (
        <svg {...common}>
          <circle cx="16" cy="16" r="10" fill="#fffbeb" stroke="#d97706" strokeWidth="1.8" />
          <circle cx="16" cy="16" r="6.5" fill="none" stroke="#d97706" strokeWidth="1.5" />
          <path d="M13.5 13.5l5 5m0-5-5 5" stroke="#d97706" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
      );
    case 'task':
      return (
        <svg {...common}>
          <rect x="4" y="8" width="24" height="16" rx="4.5" fill="#eff6ff" stroke="#2563eb" strokeWidth="1.8" />
          <path d="M9.5 13.5h8M9.5 17.5h13" stroke="#3b82f6" strokeWidth="1.6" strokeLinecap="round" />
        </svg>
      );
    case 'userTask':
      return (
        <svg {...common}>
          <rect x="4" y="8" width="24" height="16" rx="4.5" fill="#eff6ff" stroke="#2563eb" strokeWidth="1.8" />
          <circle cx="11" cy="13.6" r="2.1" fill="#2563eb" />
          <path d="M7.6 19.6c.4-2 1.8-3 3.4-3s3 1 3.4 3" stroke="#2563eb" strokeWidth="1.5" strokeLinecap="round" />
          <path d="M17.5 14h6M17.5 18h4" stroke="#3b82f6" strokeWidth="1.5" strokeLinecap="round" />
        </svg>
      );
    case 'serviceTask':
      return (
        <svg {...common}>
          <rect x="4" y="8" width="24" height="16" rx="4.5" fill="#eef2ff" stroke="#4f46e5" strokeWidth="1.8" />
          <circle cx="12" cy="16" r="3.4" fill="none" stroke="#4f46e5" strokeWidth="1.6" />
          <path d="M12 10.8v1.8M12 19.4v1.8M6.8 16h1.8M15.4 16h1.8M8.3 12.3l1.3 1.3M14.4 18.4l1.3 1.3M15.7 12.3l-1.3 1.3M9.6 18.4l-1.3 1.3" stroke="#4f46e5" strokeWidth="1.3" strokeLinecap="round" />
          <path d="M19.5 14h5M19.5 18h3" stroke="#6366f1" strokeWidth="1.5" strokeLinecap="round" />
        </svg>
      );
    case 'scriptTask':
      return (
        <svg {...common}>
          <rect x="4" y="8" width="24" height="16" rx="4.5" fill="#f0fdfa" stroke="#0d9488" strokeWidth="1.8" />
          <path d="m11.5 13.5-2.5 2.5 2.5 2.5M20.5 13.5l2.5 2.5-2.5 2.5M17.5 12.5l-3 7" stroke="#0d9488" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );
    case 'subprocess':
      return (
        <svg {...common}>
          <rect x="4" y="7" width="24" height="18" rx="4.5" fill="#eff6ff" stroke="#1d4ed8" strokeWidth="1.8" />
          <rect x="13" y="19" width="6" height="4.5" rx="1.2" fill="#fff" stroke="#1d4ed8" strokeWidth="1.2" />
          <path d="M16 20.3v2M14.9 21.3h2.2" stroke="#1d4ed8" strokeWidth="1.1" strokeLinecap="round" />
          <path d="M8 12.5h7M8 16h5" stroke="#3b82f6" strokeWidth="1.5" strokeLinecap="round" />
        </svg>
      );
    case 'callActivity':
      return (
        <svg {...common}>
          <rect x="4" y="8" width="24" height="16" rx="4.5" fill="#eff6ff" stroke="#1d4ed8" strokeWidth="2.6" />
          <path d="m13.5 13 4 3-4 3v-6Z" fill="#1d4ed8" />
        </svg>
      );
    case 'exclusiveGateway':
    case 'gateway':
      return (
        <svg {...common}>
          <path d="M16 4.5 27.5 16 16 27.5 4.5 16 16 4.5Z" fill="#fffbeb" stroke="#d97706" strokeWidth="1.8" strokeLinejoin="round" />
          <path d="m12.5 12.5 7 7m0-7-7 7" stroke="#d97706" strokeWidth="1.9" strokeLinecap="round" />
        </svg>
      );
    case 'parallelGateway':
      return (
        <svg {...common}>
          <path d="M16 4.5 27.5 16 16 27.5 4.5 16 16 4.5Z" fill="#fffbeb" stroke="#d97706" strokeWidth="1.8" strokeLinejoin="round" />
          <path d="M16 11v10M11 16h10" stroke="#d97706" strokeWidth="1.9" strokeLinecap="round" />
        </svg>
      );
    case 'inclusiveGateway':
      return (
        <svg {...common}>
          <path d="M16 4.5 27.5 16 16 27.5 4.5 16 16 4.5Z" fill="#fffbeb" stroke="#d97706" strokeWidth="1.8" strokeLinejoin="round" />
          <circle cx="16" cy="16" r="4" fill="none" stroke="#d97706" strokeWidth="1.8" />
        </svg>
      );
    case 'pool':
      return (
        <svg {...common}>
          <rect x="3" y="7" width="26" height="18" rx="2.5" fill="#f8fafc" stroke="#64748b" strokeWidth="1.6" />
          <rect x="3" y="7" width="6" height="18" rx="2" fill="#e2e8f0" stroke="#64748b" strokeWidth="1.4" />
          <path d="M9 11h16M9 15.5h12M9 20h15" stroke="#94a3b8" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
      );
    case 'lane':
      return (
        <svg {...common}>
          <rect x="4" y="9" width="24" height="14" rx="2.5" fill="#f8fafc" stroke="#64748b" strokeWidth="1.6" />
          <path d="M4 16h24" stroke="#94a3b8" strokeWidth="1.3" />
          <rect x="4" y="9" width="5" height="14" rx="1.8" fill="#e2e8f0" stroke="#64748b" strokeWidth="1.3" />
          <path d="M12.5 13h11M12.5 19h8" stroke="#94a3b8" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
      );
    case 'annotation':
      return (
        <svg {...common}>
          <path d="M9 8h18M9 8v16M9 16c5 0 8 0 13 0M9 24h12" stroke="#ca8a04" strokeWidth="1.9" strokeLinecap="round" />
          <path d="M12.5 12.5h9M12.5 19.5h6" stroke="#d97706" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
      );
    case 'group':
      return (
        <svg {...common}>
          <rect x="4" y="6" width="24" height="20" rx="4.5" fill="#f8fafc" stroke="#94a3b8" strokeWidth="1.6" strokeDasharray="4 3" />
          <path d="M9 12h9M9 16h6" stroke="#94a3b8" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
      );
    default:
      return (
        <svg {...common}>
          <rect x="4" y="8" width="24" height="16" rx="4.5" fill="#eff6ff" stroke="#2563eb" strokeWidth="1.8" />
        </svg>
      );
  }
}
