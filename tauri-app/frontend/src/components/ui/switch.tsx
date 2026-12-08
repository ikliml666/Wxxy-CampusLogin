import * as React from 'react'
import * as SwitchPrimitives from '@radix-ui/react-switch'
import { cn } from '@/lib/utils'

const Switch = React.forwardRef<
  React.ElementRef<typeof SwitchPrimitives.Root>,
  React.ComponentPropsWithoutRef<typeof SwitchPrimitives.Root> & {
    size?: 'default' | 'sm' | 'lg'
  }
>(({ className, size = 'default', ...props }, ref) => (
  <SwitchPrimitives.Root
    className={cn(
      'peer inline-flex shrink-0 cursor-pointer items-center rounded-full border-2 border-transparent shadow-sm transition-[background-color,color,box-shadow,transform] duration-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background disabled:cursor-not-allowed disabled:opacity-50 data-[state=checked]:bg-primary data-[state=unchecked]:bg-input',
      // 默认档按桌面/触摸都能点的尺寸：24 高、44 宽（accessibility.md：iOS 44x44pt、
      // macOS 28x28pt 的控制目标；原 20×36 的轨道点起来明显偏小）
      size === 'default' && 'h-6 w-11',
      size === 'sm' && 'h-5 w-9',
      size === 'lg' && 'h-7 w-12',
      className
    )}
    {...props}
    ref={ref}
  >
    <SwitchPrimitives.Thumb
      className={cn(
        'pointer-events-none block rounded-full bg-background shadow-lg ring-0 transition-transform duration-200 data-[state=unchecked]:translate-x-0',
        size === 'default' && 'h-5 w-5 data-[state=checked]:translate-x-5',
        size === 'sm' && 'h-4 w-4 data-[state=checked]:translate-x-4',
        size === 'lg' && 'h-6 w-6 data-[state=checked]:translate-x-5'
      )}
    />
  </SwitchPrimitives.Root>
))
Switch.displayName = SwitchPrimitives.Root.displayName

export { Switch }
