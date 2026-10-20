/* Copyright (c) Meta Platforms, Inc. and affiliates.
* All rights reserved.
*
* This source code is licensed under the license found in the
* LICENSE file in the root directory of this source tree.
*/

const express = require('express');
const bodyParser = require('body-parser');
const xhub = require('express-x-hub');
const { sendMessage } = require('./messageHelper');
const { textQuery } = require('./chatbot');
const SeatLayout = require('./src/seatLayout');
const fs = require('fs').promises;
const fsSync = require('fs');
const path = require('path');
const { getTrainDetails } = require('./sgrApi');

// Initialize the SeatLayout module
const seatLayout = new SeatLayout();

const app = express();

// Create uploads directory if it doesn't exist
const uploadsDir = path.join(__dirname, 'uploads');
if (!fsSync.existsSync(uploadsDir)) {
    fsSync.mkdirSync(uploadsDir, { recursive: true });
}

// Function to clean up old images for a user
async function cleanupOldImages(userId) {
    try {
        if (!fsSync.existsSync(uploadsDir)) {
            console.log('Uploads directory does not exist, creating it...');
            fsSync.mkdirSync(uploadsDir, { recursive: true });
            return;
        }

        console.log(`Cleaning up old images for user ${userId}...`);
        const files = fsSync.readdirSync(uploadsDir);
        const userFiles = files.filter(file => file.includes(userId));
        
        if (userFiles.length > 0) {
            console.log(`Found ${userFiles.length} old images to delete: ${userFiles.join(', ')}`);
            for (const file of userFiles) {
                const filePath = path.join(uploadsDir, file);
                try {
                    fsSync.unlinkSync(filePath);
                    console.log(`Successfully deleted: ${file}`);
                } catch (error) {
                    console.error(`Failed to delete file ${file}:`, error);
                }
            }
            console.log('All old images cleaned up successfully');
        } else {
            console.log('No old images found to clean up');
        }
    } catch (error) {
        console.error('Error in cleanupOldImages:', error);
    }
}

// Serve static files from uploads directory
app.use('/uploads', express.static('uploads', {
    maxAge: 0,
    etag: false,
    lastModified: false
}));

// Middleware setup
app.use(xhub({ algorithm: 'sha1', secret: process.env.APP_SECRET }));
app.use(bodyParser.json());

// Webhook verification token
const token = process.env.WHATSAPP_VERIFY_TOKEN || '3saewwOPiZyRFJEBAL5kBsO5hu0yul2kvyYOBHLh48f9bb9b3';

// Webhook verification endpoint
app.get('/webhook', (req, res) => {
  console.log('Received webhook verification request:', req.query);
  
  if (
    req.query['hub.mode'] === 'subscribe' &&
    req.query['hub.verify_token'] === token
  ) {
    console.log('Webhook verified successfully');
    res.send(req.query['hub.challenge']);
  } else {
    console.error('Failed webhook verification');
    res.sendStatus(403);
  }
});

// Webhook message handling endpoint
app.post('/webhook', async (req, res) => {
  try {
    // Extract the message details
    const entry = req.body.entry[0];
    const changes = entry.changes[0];
    const value = changes.value;
    const messages = value.messages;
    const profileName = value.contacts?.[0]?.profile?.name;
    //console.log('req.body: ', req.body); 
    if (!messages) {
      console.log('No messages in webhook');
      return res.sendStatus(200);
    }

    const message = messages[0];
    const userPhoneNumber = message.from;
    
    let messageText;
    let messageType = 'text';
    let interactiveData = null;

    // Handle different types of messages
    if (message.type === 'interactive') {
      messageType = 'interactive';
      if (message.interactive.type === 'button_reply') {
        messageText = message.interactive.button_reply.title;
        interactiveData = message.interactive.button_reply;
      } else if (message.interactive.type === 'list_reply') {
        messageText = message.interactive.list_reply.title;
        interactiveData = message.interactive.list_reply;
      }
    } else if (message.type === 'text') {
      messageText = message.text.body;
      
      // Handle special trigger words
      const lowerCaseMessage = messageText.toLowerCase();
      if (lowerCaseMessage === 'language' || lowerCaseMessage === 'lugha') {
        messageType = 'trigger';
        interactiveData = { id: 'trigger_language' };
      } else if (lowerCaseMessage === 'menu') {
        messageType = 'trigger';
        interactiveData = { id: 'trigger_menu' };
      }
    } else {
      console.log('Unsupported message type:', message.type);
      return res.sendStatus(200);
    }
    // Process the message
    const response = await textQuery(
      messageText,
      userPhoneNumber,
      messageType,
      interactiveData,
      profileName
    );
    console.log('response', response);
    // Send the response
    await sendMessage(
      process.env.WHATSAPP_PHONE_NUMBER_ID,
      process.env.WHATSAPP_ACCESS_TOKEN,
      userPhoneNumber,
      response
    );

    res.sendStatus(200);
  } catch (error) {
    console.error("Error processing webhook:", error);
    res.sendStatus(500);
  }
});

// Endpoint to get seat layout as an image for a specific railway car
app.get('/seat-layout/image/:orderNo/:userId', async (req, res) => {
  try {
    const orderNo = parseInt(req.params.orderNo);
    const userId = req.params.userId;

    // Clean up old images first
    await cleanupOldImages(userId);

    // Read user's state file
    const userFilePath = path.join(__dirname, 'states', `${userId}.json`);
    const stateData = await fs.readFile(userFilePath, 'utf8');
    const userState = JSON.parse(stateData);

    // Get the selected train from user's state
    const train = userState.booking.selectedTrain;
    if (!train || !train.trainSetRailwayCars) {
      throw new Error('Train data not found in user state');
    }

    // Get trip details
    const tripId = train.id;
    const boardId = userState.booking.fromId;
    const landId = userState.booking.toId;

    // Find the specific coach
    const car = train.trainSetRailwayCars.find(car => car.orderNo === orderNo);
    if (!car) {
      throw new Error('Railway car not found');
    }

    // Get updated train details with seat information
    const trainDetails = await getTrainDetails(boardId, landId, tripId);
    if (!trainDetails?.data?.trainSetRailwayCars) {
      throw new Error('Could not get updated train details');
    }
    
    // Find the updated coach with seat information
    const updatedCar = trainDetails.data.trainSetRailwayCars.find(c => c.orderNo === orderNo);
    if (!updatedCar) {
      throw new Error('Could not find updated coach details');
    }

    // Generate the seat layout image
    const canvas = await seatLayout.generateSeatImage(updatedCar, {
      seatWidth: 45,
      seatHeight: 40,
      padding: 6
    });
    
    // Save the image with timestamp in filename
    const timestamp = Date.now();
    const filename = `${userId}-${timestamp}.png`;
    const filePath = path.join(uploadsDir, filename);
    
    // Use synchronous file operations to ensure proper order
    const stream = canvas.createPNGStream();
    const out = fsSync.createWriteStream(filePath);
    
    await new Promise((resolve, reject) => {
      stream.pipe(out);
      out.on('finish', resolve);
      out.on('error', reject);
    });

    // Verify the file was created
    if (!fsSync.existsSync(filePath)) {
        throw new Error('Failed to save the image file');
    }

    // Return the image URL with timestamp
    const imageUrl = `/uploads/${filename}`;
    console.log(`Successfully saved image: ${filePath}`);
    res.json({ url: imageUrl });
  } catch (error) {
    console.error('Error generating seat layout:', error);
    res.status(404).send(error.message);
  }
});

// Health check endpoint
app.get('/health', (req, res) => {
  res.status(200).json({ status: 'healthy' });
});

module.exports = app;

