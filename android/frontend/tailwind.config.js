/** @type {import('tailwindcss').Config} */
export default {
  darkMode: 'class',
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  theme: {
    extend: {
      colors: {
        border: 'hsl(var(--border))',
        input: 'hsl(var(--input))',
        ring: 'hsl(var(--ring))',
        background: 'hsl(var(--background))',
        foreground: 'hsl(var(--foreground))',
        primary: {
          DEFAULT: 'hsl(var(--primary))',
          foreground: 'hsl(var(--primary-foreground))',
        },
        secondary: {
          DEFAULT: 'hsl(var(--secondary))',
          foreground: 'hsl(var(--secondary-foreground))',
        },
        destructive: {
          DEFAULT: 'hsl(var(--destructive))',
          foreground: 'hsl(var(--destructive-foreground))',
        },
        muted: {
          DEFAULT: 'hsl(var(--muted))',
          foreground: 'hsl(var(--muted-foreground))',
        },
        // tertiary 是 HIG 的 tertiary label 语义层：比 secondary(muted-foreground) 弱一档，
        // 但仍是实色、对比度仍达 4.5:1。层级由语义令牌表达，不再靠 text-*/50 的透明度叠加
        // 制造——透明度会把文字一路压到 2.4:1。
        tertiary: {
          foreground: 'hsl(var(--tertiary-foreground))',
        },
        accent: {
          DEFAULT: 'hsl(var(--accent))',
          foreground: 'hsl(var(--accent-foreground))',
        },
        popover: {
          DEFAULT: 'hsl(var(--popover))',
          foreground: 'hsl(var(--popover-foreground))',
        },
        card: {
          DEFAULT: 'hsl(var(--card))',
          foreground: 'hsl(var(--card-foreground))',
        },
        success: {
          DEFAULT: 'hsl(var(--success))',
          foreground: 'hsl(var(--success-foreground))',
        },
        warning: {
          DEFAULT: 'hsl(var(--warning))',
          foreground: 'hsl(var(--warning-foreground))',
        },
        info: {
          DEFAULT: 'hsl(var(--info))',
          foreground: 'hsl(var(--info-foreground))',
        },
      },
      borderRadius: {
        lg: 'var(--radius)',
        md: 'calc(var(--radius) - 2px)',
        sm: 'calc(var(--radius) - 4px)',
      },
      fontFamily: {
        // 系统字体优先（typography.md：优先使用平台系统字体，自定义字体只用于品牌表达）。
        // 原栈把 Inter 放在首位，但项目并未加载 Inter 字体文件，实际一直靠回退渲染；
        // 显式回退链让 Windows 用 Segoe UI Variable、macOS 用 SF、中文落到雅黑/思源，
        // 各平台都拿到系统为该语种调校过的字形与字重。
        sans: ['system-ui', '-apple-system', 'BlinkMacSystemFont', '"Segoe UI Variable Text"', '"Segoe UI"', 'Roboto', '"Helvetica Neue"', '"PingFang SC"', '"Microsoft YaHei"', '"Noto Sans SC"', 'sans-serif'],
        mono: ['JetBrains Mono', 'Fira Code', 'Consolas', 'monospace'],
      },
      animation: {
        'bounce-soft': 'bounceSoft 2s ease-in-out infinite',
        'shimmer': 'shimmer 2s linear infinite',
        'refresh-hover': 'refreshHover 0.5s ease-in-out',
        'refresh-spin': 'refreshSpin 0.8s linear infinite',
        'icon-hover-rotate': 'iconHoverRotate 0.4s ease-in-out',
        'icon-hover-wiggle': 'iconHoverWiggle 0.4s ease-in-out',
        'icon-hover-flyout': 'iconHoverFlyout 0.5s ease-in-out',
      },
      keyframes: {
        bounceSoft: {
          '0%, 100%': { transform: 'translateY(0)' },
          '50%': { transform: 'translateY(-4px)' },
        },
        shimmer: {
          '0%': { backgroundPosition: '-200% 0' },
          '100%': { backgroundPosition: '200% 0' },
        },
        refreshHover: {
          '0%': { transform: 'rotate(0deg)' },
          '100%': { transform: 'rotate(180deg)' },
        },
        iconHoverRotate: {
          '0%': { transform: 'rotate(0deg)' },
          '100%': { transform: 'rotate(180deg)' },
        },
        iconHoverWiggle: {
          '0%, 100%': { transform: 'rotate(0deg)' },
          '25%': { transform: 'rotate(-12deg)' },
          '75%': { transform: 'rotate(12deg)' },
        },
        iconHoverFlyout: {
          '0%': { transform: 'translate(0, 0) scale(1)', opacity: '1' },
          '40%': { transform: 'translate(3px, -3px) scale(1.3)', opacity: '0.7' },
          '100%': { transform: 'translate(0, 0) scale(1)', opacity: '1' },
        },
        refreshSpin: {
          '0%': { transform: 'rotate(0deg)' },
          '100%': { transform: 'rotate(360deg)' },
        },
      },
      backdropBlur: {
        xs: '2px',
      },
    },
  },
  plugins: [],
}
