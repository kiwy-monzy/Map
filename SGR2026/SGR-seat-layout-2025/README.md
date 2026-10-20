# Seat Layout

A Node.js module for generating and managing train seat layouts with support for various seat types and visual representation.

## Installation

```bash
npm install seat-layout
```

## Features

- Generate seat layouts for train cars
- Automatic seat numbering
- Support for multiple seat types (regular, disabled, WC, luggage)
- Visual representation using HTML5 Canvas
- Customizable seat sizes and padding

## Usage

```javascript
const SeatLayout = require('seat-layout');

// Initialize with custom options (optional)
const layout = new SeatLayout({
  imagesPath: './custom-images' // Optional: custom path to seat images
});

// Example car data
const car = {
  hasSeat: true,
  rowCount: 4,
  columnCount: 6,
  seats: [
    { row: 1, column: 1, seatTypeId: 39, isAvailable: true },
    // ... more seats
  ]
};

// Generate seat layout with numbering
const processedSeats = layout.generateSeatLayout(car);

// Generate seat layout image
async function generateImage() {
  const canvas = await layout.generateSeatImage(car, {
    seatWidth: 45,  // Optional: customize seat size
    seatHeight: 40,
    padding: 6
  });
  
  // Use the canvas as needed (e.g., save to file, convert to stream)
  const buffer = canvas.toBuffer('image/png');
}
```

## Seat Types

- 39: Regular Seat
- 40: Luggage
- 41: WC (Bathroom)
- 42: Cancelled
- 43: Disabled Passenger Seat

## Requirements

- Node.js >= 14.0.0
- Canvas support (node-canvas)

## License

ISC 