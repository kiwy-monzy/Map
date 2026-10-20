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
        // Track available seats by position
        this.availableSeats = {
            window: [],    // A and E seats
            aisle: [],     // B and D seats
            center: []     // C seats
        };
    }

    getColumnLabel(column, isEconomy){
        if (isEconomy) {
            switch (column) {
                case 5: return 'A'; // Rightmost window
                case 4: return 'B'; // Right aisle
                case 3: return ''; // Center aisle
                case 2: return 'D'; // Left aisle
                case 1: return 'E'; // Leftmost window
                default: return '';
            }
        } else {
            switch (column) {
                case 4: return 'A'; // Rightmost window
                case 3: return 'B'; // Right aisle
                case 2: return ''; // Center aisle
                case 1: return 'D'; // Left aisle
                default: return '';
            }
        }
    };
    
    validateSeatSelection(seatCode, coach, seats, coachType) {
        // Get coach type from name if not provided
        const coachName = coach.name.toUpperCase();
        const isEconomy = coachType === "ECONOMY" || coachName.includes("ECB");
        const isRoyal = coachType === "ROYAL" || coachName.includes("ROYAL");
        const isBusiness = coachType === "BUSINESS" || coachName.includes("BCB");
        const isHandicapped = coachName.includes("HANDICAPPED");

        // Normalize seat code and parse row and column
        const normalizedCode = seatCode.toUpperCase().trim();
        
        // Try both formats: number+letter (17D) and letter+number (D17)
        let match = normalizedCode.match(/^(\d+)([A-E])$/);  // Try number+letter first
        if (!match) {
            match = normalizedCode.match(/^([A-E])(\d+)$/);  // Try letter+number
            if (match) {
                // Swap the groups to maintain consistent processing
                match = [match[0], match[2], match[1]];
            }
        }
        
        if (!match) {
            return {
                valid: false,
                message: "Invalid seat format. Please use format like '12A' or 'A12'"
            };
        }

        const [, rowStr, colLetter] = match;
        const row = parseInt(rowStr);

        // Find the selected seat in the seats array
        const seat = seats.find(s => 
            s.seatTypeId === 39 && 
            s.row === row &&
            s.columnDescription === colLetter
        );

        if (!seat) {
            // Format available seats message
            let message = "Invalid seat selection. Available seats:\n\n";
            const availableSeats = seats
                .filter(s => s.seatTypeId === 39 && s.isAvailable)
                .map(s => s.columnDescription + s.newSeatNo)
                .sort();
            
            if (availableSeats.length > 0) {
                message += availableSeats.join(", ");
            } else {
                message += "No seats available in this coach";
            }
            
            return {
                valid: false,
                message: message
            };
        }

        if (!seat.isAvailable) {
            return {
                valid: false,
                message: "This seat is already taken"
            };
        }

        if (isHandicapped && !coach.hasDisabledPassengerSeat) {
            return {
                valid: false,
                message: "This coach is reserved for passengers requiring handicapped access"
            };
        }

        // Determine seat position
        let position;
        if (isEconomy) {
            switch (colLetter) {
                case 'A': position = "Window seat (right)"; break;
                case 'B': position = "Aisle seat (right)"; break;
                case 'C': position = "Center seat"; break;
                case 'D': position = "Aisle seat (left)"; break;
                case 'E': position = "Window seat (left)"; break;
            }
        } else {
            switch (colLetter) {
                case 'A': position = "Window seat (right)"; break;
                case 'B': position = "Aisle seat (right)"; break;
                case 'D': position = "Aisle seat (left)"; break;
            }
        }

        return {
            valid: true,
            seat: seat,
            coachType: isRoyal ? "ROYAL" : isBusiness ? "BUSINESS" : "ECONOMY",
            isHandicapped: isHandicapped,
            seatNumber: `${row}${colLetter}`,  // Return in standard format
            price: this.getSeatPrice(coachType || (isRoyal ? "ROYAL" : isBusiness ? "BUSINESS" : "ECONOMY"), isHandicapped),
            details: {
                row: seat.row,
                column: seat.column,
                colLetter: seat.columnDescription,
                position: position
            }
        };
    };
    
    getPositionDescription(colLetter, isEconomy){
        if (isEconomy) {
            switch (colLetter) {
                case 'A': return 'Window seat (right)';
                case 'B': return 'Aisle seat (right)';
                case 'D': return 'Aisle seat (left)';
                case 'E': return 'Window seat (left)';
                default: return '';
            }
        } else {
            switch (colLetter) {
                case 'A': return 'Window seat (right)';
                case 'B': return 'Aisle seat (right)';
                case 'D': return 'Aisle seat (left)';
                default: return '';
            }
        }
    };
    
    getSeatPrice(coachType, isHandicapped) {
        // Base prices (you should adjust these according to your needs)
        const basePrices = {
            ROYAL: 50000,
            BUSINESS: 30000,
            ECONOMY: 18000
        };
    
        let price = basePrices[coachType] || basePrices.ECONOMY;
        
        // Apply any special pricing rules
        if (isHandicapped) {
            // Maybe apply a discount for handicapped seats
            price = price * 0.8; // 20% discount example
        }
    
        return price;
    };
    nameSeats(seats, rowCount, columnCount) {
        if (!seats || !Array.isArray(seats)) {
            throw new Error("Invalid seats array");
        }

        let seatNumber = 1;
        
        // First sort seats by row and column
        const sortedSeats = [...seats].sort((a, b) => {
            if (a.row === b.row) {
                return a.column - b.column;
            }
            return a.row - b.row;
        });

        // Determine if it's an economy coach based on column count
        const isEconomy = columnCount === 5;

        // Process each seat
        sortedSeats.forEach(seat => {
            if (seat.seatTypeId === 39) {
                // Add seat number
                seat.newSeatNo = seatNumber.toString();
                seatNumber++;
            }
        });

        return sortedSeats;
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

        // Reset available seats
        this.availableSeats = {
            window: [],
            aisle: [],
            center: []
        };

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
        const legendHeight = 180;
        const legendPadding = 20;
        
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

        // Process seats
        const namedSeats = car.seats;
        const isEconomy = columnCount === 5;

        // Draw seats and track available ones
        for (let row = 1; row <= rowCount; row++) {
            const rowSeats = namedSeats.filter(s => s.row === row);
            rowSeats.sort((a, b) => a.column - b.column);

            for (const seat of rowSeats) {
                const x = padding + ((row - 1) * (seatSize.width + padding));
                const y = titleHeight + padding + ((seat.column - 1) * (seatSize.height + padding));

                if (seat.seatTypeId === 42) continue;

                let imgPath;
                if (seat.seatTypeId === 39) {
                    imgPath = seat.isAvailable ? this.images[39].available : this.images[39].occupied;
                    
                    // Track available seats
                    if (seat.isAvailable) {
                        const seatCode = seat.newSeatNo + seat.columnDescription;
                        if (['A', 'E'].includes(seat.columnDescription)) {
                            this.availableSeats.window.push(seatCode);
                        } else if (['B', 'D'].includes(seat.columnDescription)) {
                            this.availableSeats.aisle.push(seatCode);
                        } else if (seat.columnDescription === 'C') {
                            this.availableSeats.center.push(seatCode);
                        }
                    }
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
                        
                        // Draw white background for the label
                        //ctx.fillStyle = 'white';
                        //ctx.fillRect(-seatSize.width/2 + 8, -seatSize.height/2 + 5, 30, 35);
                        
                        // Draw the column description (A,B,C,D,E)
                        ctx.fillStyle = 'black';
                        ctx.font = 'bold 14px Arial';
                        ctx.fillText(seat.columnDescription, 0, -5);
                        
                        // Draw the seat number below
                        ctx.font = 'bold 14px Arial';
                        ctx.fillText(seat.newSeatNo || '', 0, 15);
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

        // Draw separator line and legend
        ctx.strokeStyle = '#CCCCCC';
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, layoutHeight + titleHeight + legendPadding/2);
        ctx.lineTo(canvas.width, layoutHeight + titleHeight + legendPadding/2);
        ctx.stroke();

        await this.drawLegend(ctx, legendPadding, layoutHeight + titleHeight + legendPadding, canvas.width - 2*legendPadding);

        return canvas;
    }

    // Function to handle seat layout image generation
    async  generateSeatLayoutImage(orderNo) {
        const car = tripsData.data.trainSetRailwayCars.find(car => car.orderNo === orderNo);
        
        if (!car) {
            throw new Error('Railway car not found');
        }
    
        return await seatLayout.generateSeatImage(car, {
            seatWidth: 45,
            seatHeight: 40,
            padding: 6
        });
    }
}

module.exports = SeatLayout; 