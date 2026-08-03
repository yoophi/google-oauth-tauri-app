import type { ImgHTMLAttributes } from "react";
import { cn } from "@/shared/lib/cn";

export function Avatar({ className, ...props }: ImgHTMLAttributes<HTMLImageElement>) {
  return (
    <span
      className={cn(
        "inline-flex size-14 shrink-0 overflow-hidden rounded-full border border-border bg-secondary p-0.5",
        className,
      )}
    >
      <img className="size-full rounded-full object-cover" {...props} />
    </span>
  );
}

