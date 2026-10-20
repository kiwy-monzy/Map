const { createCanvas, loadImage } = require('canvas');
const path = require('path');
const fs = require('fs');

// Seat types data
const seatTypes = [
    { code: 43, id: 43, title: 'Disabled Passenger Seat', price: null },
    { code: 42, id: 42, title: 'Cancelled', price: null },
    { code: 41, id: 41, title: 'Wc', price: null },
    { code: 40, id: 40, title: 'Luggage', price: null },
    { code: 39, id: 39, title: 'Seat', price: null }
];

class SeatLayout {
    constructor(options = {}) {
        this.imagesPath = options.imagesPath || path.join(__dirname, '..', 'images');
        this.images = {
            39: {  // Regular Seat
                available: path.join(this.imagesPath, 'seat-available.png'),
                occupied: path.join(this.imagesPath, 'seat-occupied.png')
            },
            40: path.join(this.imagesPath, 'luggage.png'),     // Luggage
            41: path.join(this.imagesPath, 'wc.png'),          // WC
            43: path.join(this.imagesPath, 'disabled.png')     // Disabled Passenger Seat
        };
    }

    nameSeats(seats, rowCount, columnCount) {
        if (!seats || !Array.isArray(seats)) {
            throw new Error("Invalid seats array");
        }

        let seatNumber = 1;
        
        const sortedSeats = [...seats].sort((a, b) => {
            if (a.row === b.row) {
                return a.column - b.column;
            }
            return a.row - b.row;
        });

        sortedSeats.forEach(seat => {
            if (seat.seatTypeId === 39) {
                seat.newSeatNo = seatNumber.toString();
                seatNumber++;
            }
        });

        return seats;
    }

    generateSeatLayout(car) {
        if (!car.hasSeat || !car.seats) {
            throw new Error("Railway car has no seats");
        }

        const rowCount = car.rowCount;
        const columnCount = car.columnCount;
        return this.nameSeats(car.seats, rowCount, columnCount);
    }

    async drawLegend(ctx, startX, startY, maxWidth) {
        const legendPadding = 10;
        const itemHeight = 35;  // Reduced height between items
        const iconSize = 25;    // Slightly smaller icons
        const textPadding = 10;
        const columnWidth = maxWidth / 2 - legendPadding;
        
        // Draw "Seat Types" text
        ctx.font = 'bold 16px Arial';
        ctx.fillStyle = 'black';
        ctx.textBaseline = 'middle';
        ctx.textAlign = 'center';
        ctx.fillText('Seat Types', startX + maxWidth/2, startY);
        
        let currentY = startY + 35;  // Reduced spacing after title

        // Function to draw a single legend item
        const drawLegendItem = async (x, y, img, label, rotate = false) => {
            ctx.save();
            if (rotate) {
                ctx.translate(x + iconSize/2, y + iconSize/2);
                ctx.rotate(Math.PI / -2);
                ctx.drawImage(img, -iconSize/2, -iconSize/2, iconSize, iconSize);
            } else {
                ctx.drawImage(img, x, y, iconSize, iconSize);
            }
            ctx.restore();

            ctx.textAlign = 'left';
            ctx.fillText(label, x + iconSize + textPadding, y + iconSize/2);
        };

        // Left column items
        const leftX = startX;
        let itemY = currentY;

        // Available Seat
        await drawLegendItem(
            leftX,
            itemY,
            await loadImage(this.images[39].available),
            'Available Seat',
            true
        );

        // Disabled Seat
        itemY += itemHeight;
        await drawLegendItem(
            leftX,
            itemY,
            await loadImage(this.images[43]),
            'Disabled Seat',
            false
        );

        // WC
        itemY += itemHeight;
        await drawLegendItem(
            leftX,
            itemY,
            await loadImage(this.images[41]),
            'WC',
            false
        );

        // Right column items
        const rightX = startX + columnWidth + legendPadding;
        itemY = currentY;

        // Occupied Seat
        await drawLegendItem(
            rightX,
            itemY,
            await loadImage(this.images[39].occupied),
            'Occupied Seat',
            true
        );

        // Luggage
        itemY += itemHeight;
        await drawLegendItem(
            rightX,
            itemY,
            await loadImage(this.images[40]),
            'Luggage',
            false
        );

        return itemY + itemHeight + legendPadding;
    }

    async generateSeatImage(car, options = {}) {
        if (!car.seats || !Array.isArray(car.seats)) {
            throw new Error("No seats found for the railway car");
        }

        const rowCount = car.rowCount;
        const columnCount = car.columnCount;
        const seatSize = {
            width: options.seatWidth || 45,
            height: options.seatHeight || 40
        };
        const padding = options.padding || 6;

        // Calculate layout dimensions
        const layoutWidth = (rowCount * (seatSize.width + padding)) + padding;
        const layoutHeight = (columnCount * (seatSize.height + padding)) + padding;

        // Add extra space for title and legend
        const titleHeight = 40;
        const legendHeight = 180; // Reduced legend height
        const legendPadding = 20;
        
        // Create canvas in portrait orientation
        const canvas = createCanvas(
            Math.max(layoutWidth, 300),
            layoutHeight + legendHeight + titleHeight
        );
        const ctx = canvas.getContext('2d');

        // Clear background
        ctx.fillStyle = '#FFFFFF';
        ctx.fillRect(0, 0, canvas.width, canvas.height);

        // Draw coach number at top
        ctx.font = 'bold 18px Arial';
        ctx.fillStyle = 'black';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(`Coach ${car.orderNo}`, canvas.width/2, titleHeight/2);

        // Draw seats with adjusted Y position for title space
        const seatsByRow = {};
        car.seats.forEach(seat => {
            if (!seatsByRow[seat.row]) {
                seatsByRow[seat.row] = [];
            }
            seatsByRow[seat.row].push(seat);
        });

        // Draw seats
        for (let row = 1; row <= rowCount; row++) {
            const rowSeats = seatsByRow[row] || [];
            rowSeats.sort((a, b) => a.column - b.column);

            for (const seat of rowSeats) {
                const x = padding + ((row - 1) * (seatSize.width + padding));
                const y = titleHeight + padding + ((seat.column - 1) * (seatSize.height + padding));

                if (seat.seatTypeId === 42) continue;

                let imgPath;
                if (seat.seatTypeId === 39) {
                    imgPath = seat.isAvailable ? this.images[39].available : this.images[39].occupied;
                } else {
                    imgPath = this.images[seat.seatTypeId];
                }

                if (!imgPath) continue;

                try {
                    const img = await loadImage(imgPath);
                    
                    ctx.save();
                    ctx.translate(x + seatSize.width/2, y + seatSize.height/2);

                    if (seat.seatTypeId === 39) {
                        ctx.rotate(Math.PI / -2);
                        ctx.drawImage(img, 
                            -seatSize.height/2, -seatSize.width/2, 
                            seatSize.height, seatSize.width
                        );

                        // Add seat number and letter
                        ctx.fillStyle = 'black';
                        ctx.font = 'bold 14px Arial';
                        ctx.textAlign = 'center';
                        ctx.textBaseline = 'middle';
                        ctx.fillText(seat.columnDescription, 0, -8);
                        
                        ctx.font = 'bold 14px Arial';
                        ctx.fillStyle = 'white';
                        ctx.fillRect(-seatSize.width/2 + 12, -seatSize.height/2 + 17, 20, 20);
                        ctx.fillStyle = 'black';
                        ctx.fillText(seat.newSeatNo, 0, 8);
                    } else {
                        ctx.drawImage(img, 
                            -seatSize.width/2, -seatSize.height/2, 
                            seatSize.width, seatSize.height
                        );
                    }
                    
                    ctx.restore();
                } catch (imgError) {
                    console.error(`Error loading image for seat ${seat.newSeatNo || ''}`);
                }
            }
        }

        // Draw separator line
        ctx.strokeStyle = '#CCCCCC';
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, layoutHeight + titleHeight + legendPadding/2);
        ctx.lineTo(canvas.width, layoutHeight + titleHeight + legendPadding/2);
        ctx.stroke();

        // Draw legend at the bottom
        await this.drawLegend(ctx, legendPadding, layoutHeight + titleHeight + legendPadding, canvas.width - 2*legendPadding);

        return canvas;
    }
}

module.exports = SeatLayout; 