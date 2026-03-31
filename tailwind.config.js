/** @type {import('tailwindcss').Config} */
export default {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  theme: {
    extend: {
      colors: {
        primary: {
          50: '#f0fdff',
          100: '#ccfbff',
          200: '#99f6ff',
          300: '#66efff',
          400: '#33e4ff',
          500: '#00d4ff',
          600: '#00a8cc',
          700: '#008299',
          800: '#006373',
          900: '#004d5c',
        },
        accent: {
          50: '#fdf0ff',
          100: '#fbe0ff',
          200: '#f7c0ff',
          300: '#f290ff',
          400: '#ed40ff',
          500: '#ff00ff',
          600: '#cc00cc',
          700: '#990099',
          800: '#730073',
          900: '#5c005c',
        },
        success: '#00ff88',
        warning: '#ffaa00',
        danger: '#ff4444',
      },
      animation: {
        'pulse-slow': 'pulse 3s cubic-bezier(0.4, 0, 0.6, 1) infinite',
        'float': 'float 6s ease-in-out infinite',
        'slide-up': 'slideUp 0.3s ease-out',
        'fade-in': 'fadeIn 0.5s ease-out',
      },
      keyframes: {
        float: {
          '0%, 100%': { transform: 'translateY(0px)' },
          '50%': { transform: 'translateY(-10px)' },
        },
        slideUp: {
          '0%': { transform: 'translateY(10px)', opacity: '0' },
          '100%': { transform: 'translateY(0)', opacity: '1' },
        },
        fadeIn: {
          '0%': { opacity: '0' },
          '100%': { opacity: '1' },
        },
      },
      backdropBlur: {
        xs: '2px',
      },
    },
  },
  plugins: [],
}
