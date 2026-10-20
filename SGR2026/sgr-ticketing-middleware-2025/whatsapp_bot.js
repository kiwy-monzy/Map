const axios = require('axios');
const { Caches } = require('./models');
const { SGRFormatter, APIGateway } = require('./medula');
const { Utilities } = require('./utilities');
const logger = require('./logger');

class SGRWhatsAppBot {
    constructor(token) {
        this.token = token;
        this.apiGateway = new APIGateway();
    }

    async handleMessage(message) {
        try {
            const chatId = message.from;
            const text = message.text?.body || '';

            // Get or create cache for this chat
            let cache = await Caches.latestByChatId(chatId);
            if (!cache) {
                cache = new Caches({ chatId });
                await cache.save();
            }

            // Handle initial greeting
            if (text.toLowerCase() === 'hey') {
                const menu = Utilities.buildMenu({
                    body: "Welcome to SGR Ticketing Bot! Please select your language.\nKaribu kwenye SGR Ticketing Bot! Tafadhali chagua lugha.",
                    button: "Select Language / Chagua Lugha",
                    title: "Language Selection / Uchaguzi wa Lugha",
                    rows: [
                        { id: "en", title: "English", description: "Continue in English" },
                        { id: "sw", title: "Swahili", description: "Endelea kwa Kiswahili" }
                    ]
                });
                await this.sendMenu(chatId, menu);
                return;
            }

            // Handle language selection
            if (!cache.lang) {
                if (text.toLowerCase() === 'en' || text.toLowerCase() === 'english') {
                    await cache.update({ lang: 'en' });
                    const stations = await this.apiGateway.getFromLocations({}, cache);
                    const menu = Utilities.buildMenu({
                        body: "Please select your boarding station",
                        button: "Select Station",
                        title: "Available Stations",
                        rows: stations.data.map(station => ({
                            id: station.id.toString(),
                            title: station.name,
                            description: `Station ${station.id}`
                        }))
                    });
                    await this.sendMenu(chatId, menu);
                    return;
                } else if (text.toLowerCase() === 'sw' || text.toLowerCase() === 'swahili') {
                    await cache.update({ lang: 'sw' });
                    const stations = await this.apiGateway.getFromLocations({}, cache);
                    const menu = Utilities.buildMenu({
                        body: "Tafadhali chagua kituo cha kuanzia",
                        button: "Chagua Kituo",
                        title: "Vituo Vilivyopo",
                        rows: stations.data.map(station => ({
                            id: station.id.toString(),
                            title: station.name,
                            description: `Kituo ${station.id}`
                        }))
                    });
                    await this.sendMenu(chatId, menu);
                    return;
                }
            }

            // Determine current stage and process message
            const stage = this.determineStage(cache);
            const mappedData = await this.mapSarufiToSGR({
                text,
                lang: cache.lang,
                chatId
            }, stage, cache);

            // Process with API Gateway
            const response = await this.apiGateway.run(stage, mappedData);
            
            // Format and send response
            const formatted = SGRFormatter.formatResponse(response, stage, cache, cache.lang);
            await this.sendFormattedResponse(chatId, formatted);

        } catch (error) {
            logger.error(`Error handling message: ${error.message}`);
            await this.sendMessage(chatId, "Sorry, an error occurred. Please try again.");
        }
    }

    determineStage(cache) {
        if (!cache.boardingStationId) return "get_from_locations";
        if (!cache.landingStationId) return "get_to_locations";
        if (!cache.travelDate) return "search_available_trips";
        if (!cache.tripTimeTableTrainSetId) return "choose_trip";
        if (!cache.railwayId) return "choose_railway";
        if (!cache.accessToken) return "request_one_time_password";
        if (!cache.seatId) return "get_available_seats";
        if (!cache.ticketNo) return "create_a_ticket";
        return "create_ticket_bill";
    }

    async sendFormattedResponse(chatId, formatted) {
        if (typeof formatted === 'object') {
            if (formatted.text) {
                await this.sendMessage(chatId, formatted.text);
            }
            
            if (formatted.medias) {
                for (const media of formatted.medias.images || []) {
                    await this.sendImage(chatId, media.link, media.caption);
                }
            }
            
            if (formatted.body) {  // It's a menu
                await this.sendMenu(chatId, formatted);
            }
        }
    }

    async sendMessage(chatId, text) {
        try {
            await axios.post(`https://graph.facebook.com/v17.0/messages`, {
                messaging_product: "whatsapp",
                recipient_type: "individual",
                to: chatId,
                type: "text",
                text: { body: text }
            }, {
                headers: {
                    'Authorization': `Bearer ${this.token}`,
                    'Content-Type': 'application/json'
                }
            });
        } catch (error) {
            logger.error(`Error sending message: ${error.message}`);
        }
    }

    async sendImage(chatId, imageUrl, caption) {
        try {
            await axios.post(`https://graph.facebook.com/v17.0/messages`, {
                messaging_product: "whatsapp",
                recipient_type: "individual",
                to: chatId,
                type: "image",
                image: {
                    link: imageUrl,
                    caption: caption
                }
            }, {
                headers: {
                    'Authorization': `Bearer ${this.token}`,
                    'Content-Type': 'application/json'
                }
            });
        } catch (error) {
            logger.error(`Error sending image: ${error.message}`);
        }
    }

    async sendMenu(chatId, menu) {
        const message = `*${menu.title || ''}*\n\n${menu.body || ''}\n\n` +
            menu.rows.map((row, i) => 
                `${i + 1}. *${row.title}*\n   ${row.description || ''}`
            ).join('\n') +
            `\n\n${menu.button || 'Select an option'}`;
        
        await this.sendMessage(chatId, message);
    }

    async mapSarufiToSGR(data, stage, cache) {
        // Implementation similar to Python sarufi_to_sgr_mapper
        // This would map the WhatsApp input to SGR format based on stage
        return {
            ...data,
            stage,
            cache
        };
    }
}

// Example usage
const bot = new SGRWhatsAppBot('YOUR_WHATSAPP_TOKEN');

// Express server setup to handle webhooks
const express = require('express');
const app = express();
app.use(express.json());

app.post('/webhook', async (req, res) => {
    try {
        const { entry } = req.body;
        
        for (const e of entry) {
            for (const change of e.changes) {
                if (change.value.messages) {
                    for (const message of change.value.messages) {
                        await bot.handleMessage(message);
                    }
                }
            }
        }
        
        res.status(200).send('OK');
    } catch (error) {
        console.error('Webhook error:', error);
        res.status(500).send('Error');
    }
});

app.get('/webhook', (req, res) => {
    const mode = req.query['hub.mode'];
    const token = req.query['hub.verify_token'];
    const challenge = req.query['hub.challenge'];
    
    if (mode === 'subscribe' && token === 'YOUR_VERIFY_TOKEN') {
        res.status(200).send(challenge);
    } else {
        res.status(403).send('Forbidden');
    }
});

// Start server
const PORT = process.env.PORT || 3000;
app.listen(PORT, () => {
    console.log(`Server is running on port ${PORT}`);
}); 