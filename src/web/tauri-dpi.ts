// Sizes in the browser build. A page is measured in CSS pixels, so a logical
// size is just the number the app asked for.

export class LogicalSize {
  constructor(public width: number, public height: number) {}
}

export class PhysicalSize {
  constructor(public width: number, public height: number) {}

  toLogical(scale: number): LogicalSize {
    const factor = scale > 0 ? scale : 1;
    return new LogicalSize(this.width / factor, this.height / factor);
  }
}
