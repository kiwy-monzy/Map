require('dotenv').config();
const express = require('express');
const fs = require('fs');
const path = require('path');
const axios = require('axios');
const SeatLayout = require('./src/seatLayout');

const app = express();
const port = 3000;

const whatsapp_token = process.env.WHATSAPP_TOKEN;
const whatsapp_id = process.env.WHATSAPP_ID;
const whatsapp_business_id = process.env.WHATSAPP_BUSINESS_ID;
// Middleware
app.use(express.static('public'));
app.use(express.json());

// Initialize the SeatLayout module
const seatLayout = new SeatLayout();

// Load trips data from tripsData.json
const tripsData = JSON.parse(fs.readFileSync('tripsData.json', 'utf8'));

// Endpoint to get trips data as JSON
app.get('/trips/json', (req, res) => {
    res.json(tripsData);
});

// Function to handle seat layout image generation
async function generateSeatLayoutImage(orderNo) {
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
// Add new functions to send WhatsApp image and document
async function sendWhatsAppImage(phoneNumber, imageUrl, caption) {
    try {
        if (imageUrl.startsWith('/')) {
            const baseUrl = process.env.BASE_URL;
            imageUrl = `${baseUrl}${imageUrl}`;
        }


        await axios.post(
            `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
            {
                messaging_product: "whatsapp",
                recipient_type: "individual",
                to: phoneNumber,
                type: "image",
                image: { link: imageUrl, caption: caption }
            },
            {
                headers: {
                    'Authorization': `Bearer ${whatsapp_token}`,
                    'Content-Type': 'application/json'
                }
            }
        );
    } catch (error) {
        console.error('Error sending image:', error.response ? error.response.data : error.message);
        throw error;
    }
}
// Endpoint to get seat layout as an image for a specific railway car
app.get('/seat-layout/image/:orderNo', async (req, res) => {
    try {
        const orderNo = parseInt(req.params.orderNo);
        const canvas = await generateSeatLayoutImage(orderNo);
        
        res.setHeader('Content-Type', 'image/png');
        canvas.createPNGStream().pipe(res);
    } catch (error) {
        console.error('Error generating seat layout:', error);
        res.status(404).send(error.message);
    }
});

// Endpoint to serve the seat layout page with WhatsApp button
app.get('/seat-layout/:orderNo', async (req, res) => {
    const orderNo = parseInt(req.params.orderNo);
    const imageUrl = `http://localhost:${port}/seat-layout/image/${orderNo}`;
    
    const html = `
    <!DOCTYPE html>
    <html>
    <head>
        <title>Seat Layout</title>
        <style>
            body {
                font-family: Arial, sans-serif;
                max-width: 800px;
                margin: 0 auto;
                padding: 20px;
                text-align: center;
            }
            .layout-container {
                margin: 20px 0;
            }
            .whatsapp-button {
                background-color: #25D366;
                color: white;
                border: none;
                padding: 12px 24px;
                font-size: 16px;
                cursor: pointer;
                border-radius: 5px;
                text-decoration: none;
                display: inline-block;
                margin-top: 20px;
            }
            .whatsapp-button:hover {
                background-color: #128C7E;
            }
            .phone-input {
                padding: 10px;
                font-size: 16px;
                width: 200px;
                margin-top: 20px;
                border: 1px solid #ddd;
                border-radius: 4px;
            }
        </style>
    </head>
    <body>
        <h1>Seat Layout</h1>
        <div class="layout-container">
            <img src="/seat-layout/image/${orderNo}" alt="Seat Layout" id="seatImage">
        </div>
        <input type="tel" id="phone" class="phone-input" placeholder="Enter phone number" value="25537205292">
        <br>
        <a href="#" class="whatsapp-button" onclick="shareOnWhatsApp()">
            Share on WhatsApp
        </a>

        <script>
        function shareOnWhatsApp() {
            const phone = document.getElementById('phone').value.replace(/[^0-9]/g, '');
            const message = encodeURIComponent('Check out this seat layout:');
            const imageUrl = '${imageUrl}';
            
            // Create WhatsApp URL with phone number
            const whatsappUrl = \`https://wa.me/\${phone}?text=\${message}\\n\${imageUrl}\`;
            
            // Open WhatsApp in a new window
            window.open(whatsappUrl, '_blank');
        }
        </script>
    </body>
    </html>
    `;
    res.send(html);
});

// Add new endpoint to send seat layout via WhatsApp
app.get('/send-seat-layout/:orderNo/:phone', async (req, res) => {
    try {
        const orderNo = parseInt(req.params.orderNo);
        const phoneNumber = req.params.phone;
        const baseUrl = `https://localhost:${port}`;
        const imageUrl = `${baseUrl}/seat-layout/image/${orderNo}`;
        const caption = "Here's your requested seat layout";

        await sendWhatsAppImage(phoneNumber, imageUrl, caption);
        res.json({ success: true, message: 'Seat layout sent via WhatsApp' });
    } catch (error) {
        console.error('Error sending seat layout via WhatsApp:', error);
        res.status(500).json({ success: false, error: error.message });
    }
});

app.listen(port, () => {
    console.log(`Server is running on http://localhost:${port}`);
});