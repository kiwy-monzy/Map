const axios = require('axios');
const https = require('https');
const { createCanvas } = require('canvas');

const SGR_API_URL = "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Public/SearchTrip";

const headers = {
    "Content-Md5": "c353ba9aa1ae612b6527bf8663016d8d",
    "Customheaderparam": "197.250.198.0",
    "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
    "Content-Type": "application/json"
};

const searchTrips = async (bookingData) => {
    try {
        // Convert DD/MM/YYYY to ISO string
        const formatDate = (dateStr) => {
            const [day, month, year] = dateStr.split('/');
            return new Date(year, month - 1, day).toISOString();
        };

        // Fix isOneWay logic - true for oneway, false for return
        const isOneWay = bookingData.journeyType === 'oneway';

        const searchData = {
            boardingStationId: bookingData.fromId,
            landingStationId: bookingData.toId,
            date: formatDate(bookingData.departureDate),
            departureDate: formatDate(bookingData.departureDate),
            returnDate: bookingData.returnDate ? formatDate(bookingData.returnDate) : formatDate(bookingData.departureDate),
            passengerCount: bookingData.passengerCount,
            isOneWay: isOneWay,  // Will be true for oneway, false for return
            isReservation: false,
            loginType: 2,
            boardingStationName: bookingData.from,
            landingStationName: bookingData.to
        };

        console.log("Search data:", JSON.stringify(searchData, null, 2));
        console.log("Making request to SGR API with data:", searchData);
        
        const response = await axios({
            method: 'post',
            url: SGR_API_URL,
            data: searchData,
            headers: headers,
            timeout: 60000,
            httpsAgent: new https.Agent({ rejectUnauthorized: false })
        });

        return response.data;
    } catch (error) {
        console.error("Error searching trips:", error);
        throw error;
    }
};

const getTrainDetails = async (boardingStationId, landingStationId, tripTimeTableTrainSetId) => {
    try {
        const response = await axios({
            method: 'post',
            url: "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Public/TrainSetBy",
            data: {
                boardingStationId: boardingStationId,
                landingStationId: landingStationId,
                tripTimeTableTrainSetId: tripTimeTableTrainSetId
            },
            headers: headers,
            timeout: 60000,
            httpsAgent: new https.Agent({ rejectUnauthorized: false })
        });

        return response.data;
    } catch (error) {
        console.error("Error getting train details:", error);
        throw error;
    }
};

const formatTrainList = (trains, lang, translations) => {
    if (!trains || trains.length === 0) {
        return null;
    }

    // Simplified time groups without translations dependency
    const timeGroups = {
        "morning": [],
        "afternoon": [],
        "evening": []
    };

    trains.forEach(train => {
        const hour = parseInt(train.startTime.split(':')[0]);
        let group;
        if (hour >= 5 && hour < 12) {
            group = "morning";
        } else if (hour >= 12 && hour < 17) {
            group = "afternoon";
        } else {
            group = "evening";
        }
        timeGroups[group].push(train);
    });

    const sections = [];
    const t = translations[lang].booking.trainList;

    // Create sections for each time period with translations
    const periodTitles = {
        "morning": t.morning,
        "afternoon": t.afternoon,
        "evening": t.evening
    };

    Object.entries(timeGroups).forEach(([period, periodTrains]) => {
        if (periodTrains.length > 0) {
            const rows = periodTrains.map(train => {
                const startTime = train.startTime.substring(0, 5);
                const endTime = train.endTime.substring(0, 5);
                const price = train.tripsPrice === 0 ? 
                    "Contact" : 
                    `${train.tripsPrice.toLocaleString()}`;

                // Count available seats by class and format car info
                let rSeats = 0, bSeats = 0, eSeats = 0;
                train.railwayCars.forEach(car => {
                    if (car.typeName === "Royal Class") rSeats += car.emptySeats;
                    if (car.typeName === "Business") bSeats += car.emptySeats;
                    if (car.typeName === "Economy") eSeats += car.emptySeats;
                });

                // Check if train is full
                const isFull = (rSeats === 0 && bSeats === 0 && eSeats === 0);
                
                // Create seats display string
                let seatsDisplay;
                if (isFull) {
                    seatsDisplay = t.full;
                } else {
                    // Shorter format for seats
                    const seats = [];
                    if (rSeats >= 0) seats.push(`R:${rSeats || '❌'}`);
                    if (bSeats >= 0) seats.push(`B:${bSeats || '❌'}`);
                    if (eSeats >= 0) seats.push(`E:${eSeats || '❌'}`);
                    seatsDisplay = seats.join(' ');
                }
                
                // Get train name and number
                const trainName = train.tripName;
                const trainNo = train.tripTimeTableTrainSetId || "N/A";
                
                return {
                    id: `train_${trainNo}`,
                    title: `${trainName}`,
                    description: `${startTime}-${endTime}\n#${trainNo} • ${seatsDisplay}`
                };
            });

            sections.push({
                title: periodTitles[period],
                rows: rows
            });
        }
    });

    return sections;
};

const createTicket = async (bookingData, userData) => {
    try {
        // Log the input data
        console.log('Creating ticket with data:', {
            bookingData: {
                fromId: bookingData.fromId,
                toId: bookingData.toId,
                trainId: bookingData.selectedTrain.id,
                bookingKey: bookingData.selectedSeat.bookingKey,
                passengerName: bookingData.passengers[0],
                coachId: bookingData.selectedCoach.id
            },
            userData: {
                fullName: userData.fullName,
                phone: userData.phone,
                email: userData.user
            }
        });

        const ticketData = [{
            departure: {
                boardingStationId: bookingData.fromId,
                landingStationId: bookingData.toId,
                tripsTimeTableTrainsetId: bookingData.selectedTrain.id,
                accessKey: bookingData.selectedSeat.bookingKey,
                bookingType: 0,
                ticketTypeId: 4,
                passengerName: bookingData.passengers[0],
                railwayCarId: bookingData.selectedCoach.id,
                identityNo: "000000000000000",
                phone: userData.phone,
                email: userData.user,
                nationalityTypeId: 1,
                isDisabledPassenger: false,
                hasLuggage: false,
                status: null,
                paymentTypeId: 96,
                luggageTypeId: 5,
                directionType: 0,
                payerInformation: {
                    payerName: userData.fullName,
                    payerPhoneNumber: userData.phone,
                    payerEmail: userData.user,
                    payerId: null
                }
            },
            return: null
        }];

        console.log('Ticket request data:', JSON.stringify(ticketData, null, 2));
        console.log('Request headers:', {
            ...headers,
            'authorization': `Bearer ${userData.token}`
        });

        const response = await axios({
            method: 'post',
            url: "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Ticket/CreateTicket",
            data: ticketData,
            headers: {
                ...headers,
                'authorization': `Bearer ${userData.token}`
            },
            timeout: 60000,
            httpsAgent: new https.Agent({ rejectUnauthorized: false })
        });

        console.log('Ticket creation response:', response.data);
        return response.data;
    } catch (error) {
        console.error("Error creating ticket:", {
            message: error.message,
            response: error.response?.data,
            status: error.response?.status,
            headers: error.response?.headers
        });
        throw error;
    }
};

const createTicketBill = async (ticketResponse, userData, price) => {
    try {
        // Ensure we have an email by using user field if mail is not available
        const payerEmail = userData.mail || userData.user;
        
        const billData = {
            payerInformation: {
                payerName: userData.fullName,
                payerPhoneNumber: userData.phone,
                payerEmail: payerEmail,
                payerId: null
            },
            paymentItems: [{
                identifier: ticketResponse.data.ticketsNo[0],
                price: price
            }],
            issuedDevice: null,
            issuedBy: null,
            groupReference: ticketResponse.data.pnr
        };

        console.log("Bill data:", JSON.stringify(billData, null, 2));

        const response = await axios({
            method: 'post',
            url: "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Ticket/CreateTicketBill",
            data: billData,
            headers: {
                ...headers,
                'authorization': `Bearer ${userData.token}`,
                'accept': 'application/json, text/plain, */*',
                'accept-language': 'en-US',
                'access-control-allow-origin': '*'
            },
            timeout: 60000,
            httpsAgent: new https.Agent({ rejectUnauthorized: false })
        });

        return response.data;
    } catch (error) {
        console.error("Error creating ticket bill:", error);
        throw error;
    }
};

const getControlNumber = async (billId, userData) => {
    const maxRetries = 3;
    let lastError;

    for (let i = 0; i < maxRetries; i++) {
        try {
            console.log(`Getting control number for bill: ${billId} (Attempt ${i + 1}/${maxRetries})`);
            
            const response = await axios({
                method: 'post',
                url: `https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Ticket/GetControlNumberByBilldId/${billId}`,
                headers: {
                    ...headers,
                    'authorization': `Bearer ${userData.token}`,
                    'accept': 'application/json, text/plain, */*',
                    'accept-language': 'en-US',
                    'access-control-allow-origin': '*'
                },
                timeout: 60000,
                httpsAgent: new https.Agent({ rejectUnauthorized: false })
            });

            console.log('Control number response:', response.data);
            
            if (response.data && response.data.code === 200) {
                return {
                    ok: true,
                    data: response.data.data
                };
            }

            lastError = new Error(`Failed to get control number: ${response.data?.message || 'Unknown error'}`);
            
            if (i < maxRetries - 1) {
                console.log('Waiting 2 seconds before retrying...');
                await new Promise(resolve => setTimeout(resolve, 2000));
            }
        } catch (error) {
            lastError = error;
            console.error("Error getting control number:", {
                message: error.message,
                response: error.response?.data,
                status: error.response?.status
            });
            
            if (i < maxRetries - 1) {
                console.log('Waiting 2 seconds before retrying...');
                await new Promise(resolve => setTimeout(resolve, 2000));
            }
        }
    }

    throw lastError;
};

const createPaymentInstructionsImage = async (controlNumber, amount, lang = 'en') => {
    try {
        const canvas = createCanvas(800, 600);
        const ctx = canvas.getContext('2d');

        // Set background
        ctx.fillStyle = '#f8f9fa';
        ctx.fillRect(0, 0, 800, 600);

        // Add header
        ctx.fillStyle = '#004d99';
        ctx.fillRect(0, 0, 800, 80);

        // Add SGR logo text
        ctx.font = 'bold 36px Arial';
        ctx.fillStyle = '#ffffff';
        ctx.fillText('SGR E-TICKET PAYMENT', 50, 50);

        // Add control number section
        ctx.fillStyle = '#333333';
        ctx.font = 'bold 24px Arial';
        ctx.fillText('Control Number:', 50, 120);
        ctx.font = 'bold 36px Arial';
        ctx.fillStyle = '#004d99';
        ctx.fillText(controlNumber, 50, 170);

        // Add amount
        ctx.fillStyle = '#333333';
        ctx.font = 'bold 24px Arial';
        ctx.fillText('Amount to Pay:', 50, 220);
        ctx.font = 'bold 36px Arial';
        ctx.fillStyle = '#004d99';
        ctx.fillText(`TZS ${amount.toLocaleString()}`, 50, 270);

        // Add time limit warning
        ctx.fillStyle = '#ff0000';
        ctx.font = 'bold 24px Arial';
        ctx.fillText('⚠️ Time Limit: 45 minutes', 50, 320);

        // Add payment instructions
        const instructions = lang === 'sw' ? [
            "JINSI YA KULIPIA:",
            "1. Fungua App ya Benki yako au M-Pesa",
            "2. Chagua 'Lipa Bill'",
            "3. Ingiza Namba ya Malipo (Control Number)",
            "4. Thibitisha malipo",
            "",
            "⚠️ Kiti kitakuwa wazi kwa wengine baada ya dakika 45",
            "* SMS ya uthibitisho itatumwa kwenye simu yako",
            "* Tiketi yako itatumwa kwenye WhatsApp"
        ] : [
            "HOW TO PAY:",
            "1. Open your Bank App or M-Pesa",
            "2. Select 'Pay Bill'",
            "3. Enter the Control Number",
            "4. Confirm payment",
            "",
            "⚠️ Seat will be released after 45 minutes",
            "* Confirmation SMS will be sent to your phone",
            "* Your ticket will be sent via WhatsApp"
        ];

        ctx.fillStyle = '#333333';
        ctx.font = 'bold 24px Arial';
        let y = 380;
        instructions.forEach(line => {
            if (line.includes('⚠️')) {
                ctx.fillStyle = '#ff0000';
            } else {
                ctx.fillStyle = '#333333';
            }
            ctx.fillText(line, 50, y);
            y += 35;
        });

        // Add footer
        ctx.fillStyle = '#004d99';
        ctx.fillRect(0, 550, 800, 50);
        ctx.fillStyle = '#ffffff';
        ctx.font = '16px Arial';
        ctx.fillText('Tanzania Railways Corporation | Customer Care: 0800 110 042', 50, 580);

        return canvas;
    } catch (error) {
        console.error("Error creating payment instructions image:", error);
        throw error;
    }
};

module.exports = {
    searchTrips,
    formatTrainList,
    getTrainDetails,
    createTicket,
    createTicketBill,
    getControlNumber,
    createPaymentInstructionsImage
}; 