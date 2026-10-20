/* Copyright (c) Meta Platforms, Inc. and affiliates.
* All rights reserved.
*
* This source code is licensed under the license found in the
* LICENSE file in the root directory of this source tree.
*/

const axios = require('axios');
const { createCanvas } = require('canvas');
require('dotenv').config();
const fs = require('fs/promises');
const path = require('path');
const FormData = require('form-data');
const SeatLayout = require('./src/seatLayout');
const OTPRequest = require('./src/otpRequest');

// Initialize the SeatLayout module
const seatLayout = new SeatLayout();

// Environment variables
const whatsapp_token = process.env.WHATSAPP_ACCESS_TOKEN;
const whatsapp_id = process.env.WHATSAPP_PHONE_NUMBER_ID;

// Store conversation context and user language preference
// const conversationContext = new Map();

// Default price calculation function
const getSeatPrice = (coachType, isHandicapped) => {
  // Default prices in TZS
  const prices = {
    ROYAL: 95000,
    BUSINESS: 75000,
    ECONOMY: 35000,
    HANDICAPPED: 35000
  };
  return isHandicapped ? prices.HANDICAPPED : prices[coachType];
};

// Tanzania Regions for stations
const stations = [
  "Dar Es Salaam",
  "Pugu",
  "Soga",
  "Ruvu",
  "Ngerengere",
  "Morogoro",
  "Mkata",
  "Kilosa",
  "Igandu",
  "Dodoma"
];

// Also let's add station IDs for future reference
const stationIds = {
  "dar_es_salaam": 1,
  "pugu": 2,
  "soga": 3,
  "ruvu": 4,
  "ngerengere": 5,
  "morogoro": 6,
  "mkata": 8,
  "kilosa": 9,
  "igandu": 10,
  "dodoma": 12
};

const translations = {
  en: {
    greeting: "Welcome to Tanzania Railways! Please select your preferred language:",
    mainMenu: {
      header: "🚂 SGR Train Services",
      title: "Welcome to *SGR Chatbot*\nI'll help you book your ticket with ease",
      footer: "Select an option below 👇",
      bookTicket: "🎫 Book a Ticket",
      talkToAgent: "👨‍💼 Talk to Agent",
      myTickets: "📱 My Tickets"
    },
    booking: {
      selectFrom: "Please select boarding station:",
      selectFromBody: "Select your boarding station from the list below:",
      selectTo: "Please select landing station:",
      selectToBody: "Select your landing station from the list below:",
      passengerCount: "How many passengers? (Reply with a number)",
      enterName: "Please enter the name of passenger",
      invalidName: "Please enter full name with at least first and last name (e.g. 'Ali Kamwe')",
      summary: "Booking Summary\n\nFrom: {from}\nTo: {to}\nJourney Type: {journeyType}\nDeparture Date: {departureDate}{returnDate}\nPassengers:\n{passengers}",
      selectStation: "Select",
      availableStations: "Available Stations",
      travelFrom: "Board at",
      travelTo: "Land at",
      journeyHeader: "Journey type:",
      journeyBody: "Please select your journey type:",
      journeyFooter: "Select an option below 👇",
      oneWay: "One Way",
      roundJourney: "Round Journey",
      departureDate: "Please enter your departure date (DD/MM/YYYY):",
      returnDate: "Please enter your return date (DD/MM/YYYY):",
      invalidDate: "Invalid date format. Please use DD/MM/YYYY format.",
      confirmBooking: "Would you like to proceed with this booking?",
      searchingTrains: "🔍 *Searching available trains...*",
      noTrains: "❌ *No trains available for the selected route and date.*",
      confirm: "✅ CONFIRM",
      cancel: "❌ CANCEL",
      viewTrains: "View Available Trains",
      searchError: "Sorry, there was an error searching for trains. Please try again.",
      missingInfo: "Booking information is missing. Please start a new booking.",
      trainClasses: {
        regular: "Regular Class",
        economy: "Economy Class",
        business: "Business Class"
      },
      trainPeriods: {
        morning: "Morning Trains",
        afternoon: "Afternoon Trains",
        evening: "Evening Trains"
      },
      selectTrain: "Select a train to proceed with booking",
      trainInfo: "🕒 Time: {startTime} - {endTime}\n💰 Price: {price}\n🚂 Trip #{tripNo}\n💺 Available Seats:\n{seats}",
      trainList: {
        header: "{from} ➡️ {to}",
        body: "Date: {date}\nPassengers: {count}\nJourney Type: {type}",
        footer: "R=Royal | B=Business | E=Economy",
        selectButton: "Select Train",
        morning: "Morning Trains",
        afternoon: "Afternoon Trains",
        evening: "Evening Trains",
        oneWay: "One Way",
        return: "Return Journey",
        price: "Price",
        seats: "Available Seats",
        time: "Time",
        full: "❌ FULL"
      },
      trainDetails: {
        header: "Train Details",
        trainInfo: "🚂 Train: {name} (#{no})\nType: {type}",
        carInfo: "Coach {orderNo}: {type}\nAvailable Seats: {empty}",
        selectCar: "Please select a coach to view seats:",
        noSeats: "No seats available in this coach",
        noCoaches: "No coach information available.",
        enterCoachPrompt: "Please enter the coach number to view seats: (e.g. '12')",
        defaultTrainName: "SGR Train",
        defaultTrainType: "Standard Train",
        defaultCarName: "Coach {no}",
        windowSeats: "Window Seats Available: {count}",
        backToCoaches: "Send ## to view coach list again",
        trainError: "Train information not found. Please start booking again.",
        invalidCoach: "Coach not found. Please select a valid coach number.",
        availableSeats: "Available Seats"
      },
      seatSelection: {
        header: "Seat Selection",
        coachInfo: "Coach {coach}: {type}\nAvailable Seats: {available}",
        prompt: "Please select your seat by typing the seat number (e.g. 'A12')",
        legend: "Seating Guide:\n- A: Window seat (right)\n- B: Aisle seat (right)\n- C: Center seat\n- D: Aisle seat (left)\n- E: Window seat (left)",
        backToCoaches: "Send ## to go back to coach selection",
        invalidFormat: "Invalid seat format. Please use format like 'A12'",
        seatTaken: "This seat is already taken. Please choose another seat.",
        invalidSeat: "Invalid seat selection. Please choose an available seat.",
        confirmHeader: "Confirm Seat Selection",
        confirmBody: "*Selected Seat Details*\n\nCoach: {coach}\nSeat: {seat}\nPosition: {position}\nPrice: {price}",
        confirmPrompt: "Would you like to confirm this seat or choose another?",
        success: "Seat {seatNo} has been reserved for you.",
        handicappedOnly: "This coach is reserved for passengers requiring handicapped access.",
        paymentPending: "Thank you for your selection. Payment system is currently under construction. Please try again later.",
        waitingForLayout: "✅ Coach {coach} selected.\nPlease wait while seat layout is being displayed...",
        changeSeat: "Choose Another Seat",
        bookingError: "❌ Sorry, there was an error booking this seat. Please try another seat or try again later."
      }
    },
    tickets: {
      noTickets: "*No Tickets Available* 🎫\n\nYou don't have any active tickets at the moment.\n\nTo book a new ticket, select '🎫 Book a Ticket' from the main menu."
    }
  },
  sw: {
    greeting: "Karibu Tanzania Railways! Tafadhali chagua lugha unayopendelea:",
    mainMenu: {
      header: "🚂 Huduma za SGR",
      title: "Karibu kwenye *Huduma za SGR*\nNitakusaidia kununua tiketi kwa urahisi",
      footer: "Chagua chaguo lako hapa chini 👇",
      bookTicket: "🎫 Nunua Tiketi",
      talkToAgent: "👨‍💼 Ongea na Wakala",
      myTickets: "📱 Tiketi Zangu"
    },
    booking: {
      selectFrom: "Tafadhali chagua kituo cha kupandia:",
      selectFromBody: "Chagua kituo chako cha kupandia kutoka kwenye orodha ifuatayo:",
      selectTo: "Tafadhali chagua kituo cha kushukia:",
      selectToBody: "Chagua kituo chako cha kushukia kutoka kwenye orodha ifuatayo:",
      passengerCount: "Abiria wangapi? (Jibu kwa namba)",
      enterName: "Tafadhali ingiza jina la abiria wa",
      invalidName: "Tafadhali ingiza jina kamili lenye jina la kwanza na la mwisho (mfano: 'Ali Kamwe')",
      summary: "Muhtasari wa Tiketi\n\nKutoka: {from}\nKwenda: {to}\nAina ya Safari: {journeyType}\nTarehe ya Kuondoka: {departureDate}{returnDate}\nAbiria:\n{passengers}",
      selectStation: "Chagua Kituo",
      availableStations: "Vituo Vilivyopo",
      travelFrom: "Napandia",
      travelTo: "Nashukia",
      journeyHeader: "Aina ya Safari:",
      journeyBody: "Tafadhali chagua aina ya safari:",
      journeyFooter: "Chagua chaguo lako hapa chini 👇",
      oneWay: "Kwenda Tu",
      roundJourney: "Kwenda na Kurudi",
      departureDate: "Tafadhali ingiza tarehe ya kuondoka katika muundo wa (DD/MM/YYYY):",
      returnDate: "Tafadhali ingiza tarehe ya kurudi katika muundo wa (DD/MM/YYYY):",
      invalidDate: "Muundo wa tarehe si sahihi. Tafadhali tumia muundo wa DD/MM/YYYY.",
      confirmBooking: "Ungependa kuendelea na uhifadhi huu?",
      searchingTrains: "🔍 *Inatafuta treni zinazopatikana...*",
      noTrains: "❌ *Hakuna treni zinazopatikana kwa safari uliyochagua.*",
      confirm: "✅ THIBITISHA",
      cancel: "❌ GHAIRI",
      viewTrains: "Angalia Treni Zinazopatikana",
      searchError: "Samahani, kuna hitilafu. Tafadhali jaribu tena baadae.",
      missingInfo: "Taarifa za uhifadhi zimekosekana. Tafadhali anza uhifadhi mpya.",
      trainClasses: {
        regular: "Daraja la Kawaida",
        economy: "Daraja la Ekonomi",
        business: "Daraja la Biashara"
      },
      trainPeriods: {
        morning: "Treni za Asubuhi",
        afternoon: "Treni za Mchana",
        evening: "Treni za Jioni"
      },
      selectTrain: "Chagua treni kuendelea na uhifadhi",
      trainInfo: "🕒 Muda: {startTime} - {endTime}\n💰 Bei: {price}\n🚂 Safari #{tripNo}\n💺 Viti Vilivyopo:\n{seats}",
      trainList: {
        header: "{from} ➡️ {to}",
        body: "Tarehe: {date}\nAbiria: {count}\nAina ya Safari: {type}",
        footer: "R=Royal | B=Biashara | E=Ekonomi",
        selectButton: "Chagua Treni",
        morning: "Treni za Asubuhi",
        afternoon: "Treni za Mchana",
        evening: "Treni za Jioni",
        oneWay: "Kwenda Tu",
        return: "Kwenda na Kurudi",
        price: "Bei",
        seats: "Viti Vilivyopo",
        time: "Muda",
        full: "❌ IMEJAA"
      },
      trainDetails: {
        header: "Maelezo ya Treni",
        trainInfo: "🚂 Treni: {name} (#{no})\nAina: {type}",
        carInfo: "Behewa {orderNo}: {type}\nViti Vilivyopo: {empty}",
        selectCar: "Tafadhali chagua behewa kuona viti:",
        noSeats: "Hakuna viti vinavyopatikana kwenye behewa hili",
        noCoaches: "Hakuna taarifa za mabehewa zinazopatikana.",
        enterCoachPrompt: "Tafadhali ingiza namba ya behewa kuona viti (mfano: '12')",
        defaultTrainName: "Treni ya SGR",
        defaultTrainType: "Treni ya Kawaida",
        defaultCarName: "Behewa {no}",
        windowSeats: "Viti vya Dirisha Vilivyopo: {count}",
        backToCoaches: "Tuma ## kuona orodha ya mabehewa tena",
        trainError: "Taarifa za treni hazipatikani. Tafadhali anza uhifadhi mpya.",
        invalidCoach: "Behewa halipatikani. Tafadhali chagua namba sahihi ya behewa.",
        availableSeats: "Viti Vilivyopo"
      },
      seatSelection: {
        header: "Uchaguzi wa Kiti",
        coachInfo: "Behewa {coach}: {type}\nViti Vilivyopo: {available}",
        prompt: "Tafadhali chagua kiti chako kwa kuandika namba ya kiti (mfano: 'A12')",
        legend: "Mwongozo wa Viti:\n- A: Kiti cha dirisha (kulia)\n- B: Kiti cha njia (kulia)\n- C: Kiti cha kati\n- D: Kiti cha njia (kushoto)\n- E: Kiti cha dirisha (kushoto)",
        backToCoaches: "Tuma ## kurudi kwenye orodha ya mabehewa",
        invalidFormat: "Muundo wa kiti si sahihi. Tafadhali tumia muundo kama 'A12'",
        seatTaken: "Kiti hiki kimeshachukuliwa. Tafadhali chagua kiti kingine.",
        invalidSeat: "Uchaguzi wa kiti si sahihi. Tafadhali chagua kiti kilichopo.",
        confirmHeader: "Thibitisha Uchaguzi wa Kiti",
        confirmBody: "*Maelezo ya Kiti Kilichochaguliwa*\n\nBehewa: {coach}\nKiti: {seat}\nNafasi: {position}\nBei: {price}",
        confirmPrompt: "Ungependa kuthibitisha kiti hiki au kuchagua kingine?",
        success: "Kiti {seatNo} kimehifadhiwa kwa ajili yako.",
        handicappedOnly: "Behewa hili limehifadhiwa kwa abiria wenye mahitaji maalum.",
        paymentPending: "Asante kwa uchaguzi wako. Mfumo wa malipo unaendelea kujengwa. Tafadhali jaribu tena baadae.",
        waitingForLayout: "✅ Behewa namba {coach} limechaguliwa.\nTafadhali subiri ramani ya viti inaonyeshwa...",
        changeSeat: "Chagua Kiti Kingine",
        bookingError: "❌ Samahani, kuna hitilafu katika kuhifadhi kiti hiki. Tafadhali jaribu kiti kingine au jaribu tena baadae."
      }
    },
    tickets: {
      noTickets: "*Hakuna Tiketi* 🎫\n\nHuna tiketi yoyote inayotumika kwa sasa.\n\nKununua tiketi mpya, chagua '🎫 Nunua Tiketi' kutoka kwenye menyu kuu."
    },
    errors: {
      general: "Samahani, kuna hitilafu. Tafadhali jaribu tena baadae.",
      selectLanguage: "Tafadhali chagua lugha yako kwanza"
    }
  }
};

/**
 * Interactive message templates
 */
const interactiveMessages = {
  languageSelection: {
    type: "button",
    header: {
      type: "image",
      image: {
        link: "https://test.zhuzh.app/uploads/1736885836560.jpg"
      }
    },
    body: {
      text: "Karibu *{fullName}*\n\nNunua tiketi zako kwa urahisi na haraka"
    },
    footer: {
      text: "Choose Language / Chagua Lugha"
    },
    action: {
      buttons: [
        {
          type: "reply",
          reply: {
            id: "lang_en",
            title: "English 🇬🇧"
          }
        },
        {
          type: "reply",
          reply: {
            id: "lang_sw",
            title: "Kiswahili 🇹🇿"
          }
        }
      ]
    }
  },
  mainMenu: (lang) => {
    console.log('Creating main menu for language:', lang);
    return {
      type: "button",
      header: {
        type: "text",
        text: translations[lang].mainMenu.header
      },
      body: {
        text: translations[lang].mainMenu.title
      },
      footer: {
        text: translations[lang].mainMenu.footer
      },
      action: {
        buttons: [
          {
            type: "reply",
            reply: {
              id: "book_ticket",
              title: translations[lang].mainMenu.bookTicket
            }
          },
          {
            type: "reply",
            reply: {
              id: "talk_to_agent",
              title: translations[lang].mainMenu.talkToAgent
            }
          },
          {
            type: "reply",
            reply: {
              id: "my_tickets",
              title: translations[lang].mainMenu.myTickets
            }
          }
        ]
      }
    };
  },
  stationList: (lang, type, selectedFrom = null) => ({
    type: "list",
    header: {
      type: "text",
      text: type === 'from' ? 
        translations[lang].booking.selectFrom :
        translations[lang].booking.selectTo
    },
    body: {
      text: type === 'from' ? 
        translations[lang].booking.selectFromBody :
        translations[lang].booking.selectToBody
    },
    action: {
      button: translations[lang].booking.trainList.selectButton,
      sections: [
        {
          title: translations[lang].booking.availableStations,
          rows: stations
            .filter(station => type === 'from' || station !== selectedFrom) // Remove boarding station from landing list
            .map(station => ({
              id: `${type}_${station.toLowerCase().replace(/\s+/g, '_')}`,
              title: station,
              description: `${type === 'from' ? translations[lang].booking.travelFrom : translations[lang].booking.travelTo} ${station}`
            }))
        }
      ]
    }
  }),
  journeyType: (lang) => ({
    type: "button",
    header: {
      type: "text",
      text: translations[lang].booking.journeyHeader
    },
    body: {
      text: translations[lang].booking.journeyBody
    },
    footer: {
      text: translations[lang].booking.journeyFooter
    },
    action: {
      buttons: [
        {
          type: "reply",
          reply: {
            id: "journey_oneway",
            title: translations[lang].booking.oneWay
          }
        },
        {
          type: "reply",
          reply: {
            id: "journey_round",
            title: translations[lang].booking.roundJourney
          }
        }
      ]
    }
  }),
  bookingSummary: (lang, booking) => ({
    type: "button",
    header: {
      type: "text",
      text: "🎫 " + translations[lang].booking.summary.split('\n')[0]  // Use first line of summary as header
    },
    body: {
      text: translations[lang].booking.summary
        .replace('{from}', booking.from)
        .replace('{to}', booking.to)
        .replace('{journeyType}', booking.journeyType === 'return' ? 
          translations[lang].booking.roundJourney : 
          translations[lang].booking.oneWay)
        .replace('{departureDate}', booking.departureDate)
        .replace('{returnDate}', booking.journeyType === 'return' ? 
          `\nTarehe ya Kurudi: ${booking.returnDate}` : '')
        .replace('{passengers}', booking.passengers.map((name, i) => 
          `${i + 1}. ${name}`).join('\n'))
    },
    footer: {
      text: translations[lang].booking.confirmBooking
    },
    action: {
      buttons: [
        {
          type: "reply",
          reply: {
            id: "booking_confirm",
            title: translations[lang].booking.confirm
          }
        },
        {
          type: "reply",
          reply: {
            id: "booking_cancel",
            title: translations[lang].booking.cancel
          }
        }
      ]
    }
  }),
  trainList: (lang, booking, sections) => ({
    type: "list",
    header: {
      type: "text",
      text: translations[lang].booking.trainList.header
        .replace("{from}", booking.from)
        .replace("{to}", booking.to)
    },
    body: {
      text: translations[lang].booking.trainList.body
        .replace("{date}", booking.departureDate)
        .replace("{count}", booking.passengerCount)
        .replace("{type}", booking.journeyType === 'return' ? 
          translations[lang].booking.trainList.return : 
          translations[lang].booking.trainList.oneWay)
    },
    footer: {
      text: translations[lang].booking.trainList.footer
    },
    action: {
      button: translations[lang].booking.trainList.selectButton,
      sections: sections
    }
  })
};

/**
 * Process the message and generate a response
 */
const isValidDate = (dateStr) => {
  const regex = /^(\d{2})\/(\d{2})\/(\d{4})$/;
  if (!regex.test(dateStr)) return false;
  
  const [, day, month, year] = dateStr.match(regex);
  const date = new Date(year, month - 1, day);
  return date instanceof Date && !isNaN(date) && 
         date.getDate() == day && 
         date.getMonth() == month - 1 && 
         date.getFullYear() == year &&
         date >= new Date();
};

// Import the SGR API functions
const { searchTrips, formatTrainList, getTrainDetails, createTicket, createTicketBill, getControlNumber, createPaymentInstructionsImage } = require('./sgrApi');

// Add name validation function
const isValidName = (name) => {
  // Split name by spaces and filter out empty strings
  const nameParts = name.trim().split(/\s+/).filter(part => part.length > 0);
  // Check if there are at least 2 parts
  return nameParts.length >= 2;
};

// Add seat selection process handler function
const handleSeatSelectionProcess = async (context, text, userId, type, interactiveData) => {
  console.log('Handling seat selection process', {
    step: context.step,
    text,
    type,
    interactiveData
  });

  const t = translations[context.language];

  // Handle coach selection
  if (context.step === 'select_coach') {
    if (text === '##') {
      const coachList = handleCoachList(context, t);
      return {
        text: coachList.text
      };
    }

    const selectedCoach = parseInt(text);
    if (!isNaN(selectedCoach)) {
      const result = await handleCoachSelection(context, selectedCoach, userId, t);
      if (result.skipProcessing) {
        return null;
      }
      await saveConversationState(userId, context);
      return result;
    }

    return {
      text: t.booking.trainDetails.invalidCoach
    };
  }

  // Handle seat selection - simple acknowledgment
  if (context.step === 'select_seat') {
    if (text === '##') {
      context = resetSeatSelection(context);
      const coachList = handleCoachList(context, t);
      return {
        text: coachList.text
      };
    }

    return await handleSeatSelection(context, text, t);
  }

  return { text: null };
};

// Helper functions for seat selection process
const handleCoachList = (context, t) => {
  const train = context.booking.selectedTrain;
  const cars = (train.trainSetRailwayCars || []).sort((a, b) => a.orderNo - b.orderNo);
  
  // Get translations based on language
  const isSwahili = context.language === 'sw';
  
  let message = `${t.booking.trainDetails.header}\n\n`;
  message += `${t.booking.trainDetails.selectCar}\n\n`;

  if (cars.length > 0) {
    cars.forEach(car => {
      // Get coach type
      let coachType = "ECONOMY";
      if (car.name.includes("ROYAL")) {
        coachType = "ROYAL";
      } else if (car.name.includes("BUSINESS") || car.name.includes("BCB")) {
        coachType = "BUSINESS";
      }

      // Get window seats count
      const windowSeats = car.seats ? car.seats.filter(s => 
        s.seatTypeId === 39 && 
        s.isAvailable && 
        ((car.name.includes("ECB") && (s.column === 1 || s.column === 5)) || 
         (!car.name.includes("ECB") && s.column === 4))
      ).length : 0;

      // Format coach info based on language
      if (isSwahili) {
        message += `Behewa ${car.orderNo}: ${coachType}\n`;
        message += `Viti Vilivyopo: ${Math.max(0, car.emptySeats || 0)}\n`;
      } else {
        message += `Coach ${car.orderNo}: ${coachType}\n`;
        message += `Available Seats: ${Math.max(0, car.emptySeats || 0)}\n`;
      }
      
      // Add window seats info based on language
      if (isSwahili) {
        message += `Viti vya Dirisha Vilivyopo: ${windowSeats}\n`;
      } else {
        message += `Window Seats Available: ${windowSeats}\n`;
      }
      message += `───────────\n`;
    });
    message += "\n" + t.booking.trainDetails.enterCoachPrompt;
  } else {
    message += t.booking.trainDetails.noCoaches;
  }

  return { text: message };
};

async function uploadMediaToWhatsApp(base64Data) {
  try {
    // First upload to WhatsApp as form-data
    const formData = new FormData();
    formData.append('messaging_product', 'whatsapp');
    formData.append('type', 'image/png');
    
    // Convert base64 to buffer
    const imageBuffer = Buffer.from(base64Data, 'base64');
    formData.append('file', imageBuffer, {
      filename: 'seat_layout.png',
      contentType: 'image/png',
    });

    // Upload the media to WhatsApp servers
    const response = await axios.post(
      `https://graph.facebook.com/v20.0/${whatsapp_id}/media`,
      formData,
      {
        headers: {
          'Authorization': `Bearer ${whatsapp_token}`,
          ...formData.getHeaders()
        }
      }
    );

    if (!response.data || !response.data.id) {
      throw new Error('No media ID received from WhatsApp');
    }

    return response.data.id; // Return the media ID
        } catch (error) {
    console.error('Error uploading media to WhatsApp:', error.response?.data || error);
    throw error;
  }
}

const handleCoachSelection = async (context, selectedCoach, userId, t) => {
  const train = context.booking.selectedTrain;
  
  if (!train?.trainSetRailwayCars) {
    return { 
      text: t.booking.trainDetails.invalidCoach
    };
  }

  const coach = train.trainSetRailwayCars.find(car => car.orderNo === selectedCoach);
  
  if (!coach) {
    return { 
      text: t.booking.trainDetails.invalidCoach
    };
  }

  context.booking.selectedCoach = coach;
  
  // Determine coach type
  let coachType = "ECONOMY";
  if (coach.name.includes("ROYAL")) {
    coachType = "ROYAL";
  } else if (coach.name.includes("BUSINESS") || coach.name.includes("BCB")) {
    coachType = "BUSINESS";
  }
  context.booking.coachType = coachType;

  try {
    // Get available seats information
    const availableSeats = coach.seats ? coach.seats.filter(s => s.seatTypeId === 39 && s.isAvailable)
      .map(s => s.columnDescription + s.newSeatNo).sort() : [];

    // Create text message with seat selection instructions
    const messageText = `${t.booking.seatSelection.header}\n\n` +
            t.booking.seatSelection.coachInfo
              .replace('{coach}', selectedCoach)
              .replace('{type}', coachType)
              .replace('{available}', coach.emptySeats) + '\n\n' +
            t.booking.seatSelection.prompt + '\n\n' +
            t.booking.seatSelection.legend + '\n\n' +
            (availableSeats.length > 0 ? 
              `*${t.booking.trainDetails.availableSeats}:*\n${availableSeats.join(', ')}\n\n` : '') +
            t.booking.seatSelection.backToCoaches;

        // Always fetch fresh train details with seat information
        const trainDetails = await getTrainDetails(context.booking.fromId, context.booking.toId, context.booking.selectedTrain.id);
        if (!trainDetails?.data?.trainSetRailwayCars) {
      return {
        text: t.booking.trainDetails.invalidCoach
      };
        }
        
        // Find the updated coach with seat information
        const updatedCar = trainDetails.data.trainSetRailwayCars.find(c => c.orderNo === selectedCoach);        
    if (!updatedCar) {
      return {
        text: t.booking.trainDetails.invalidCoach
      };
    }

    // Generate the seat layout image with fresh data and trip details
        const canvas = await seatLayout.generateSeatImage(updatedCar, {
          seatWidth: 45,
          seatHeight: 40,
      padding: 6,
      tripDetails: {
        from: context.booking.from,
        to: context.booking.to,
        date: context.booking.departureDate,
        time: `${context.booking.selectedTrain.departureTime} - ${context.booking.selectedTrain.arrivalTime}`,
        availableSeats: updatedCar.emptySeats
      }
    });
    
    try {
      // Convert canvas to base64 string and remove data URL prefix
      const base64String = canvas.toDataURL().replace(/^data:image\/png;base64,/, '');
      
      // Upload the image to WhatsApp and get media ID
      const mediaId = await uploadMediaToWhatsApp(base64String);
      console.log('Successfully uploaded image, got media ID:', mediaId);

      // First send confirmation message
      await axios.post(
        `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
        {
          messaging_product: "whatsapp",
          recipient_type: "individual",
          to: userId,
          type: "text",
          text: {
            preview_url: false,
            body: t.booking.seatSelection.waitingForLayout.replace('{coach}', selectedCoach)
          }
        },
        {
          headers: {
            'Authorization': `Bearer ${whatsapp_token}`,
            'Content-Type': 'application/json'
          }
        }
      );

      // Then send the image with caption
      await axios.post(
        `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
        {
          messaging_product: "whatsapp",
          recipient_type: "individual",
          to: userId,
          type: "image",
          image: {
            id: mediaId,
            caption: messageText
          }
        },
        {
          headers: {
            'Authorization': `Bearer ${whatsapp_token}`,
            'Content-Type': 'application/json'
          }
        }
      );
      
      // Update context step and save state
      context.step = 'select_seat';
      context.expectedAction = 'select_seat_number';
      await saveConversationState(userId, context);
      
      // Return a response that won't trigger further processing
      return { text: null, skipProcessing: true };
      
    } catch (apiError) {
      console.error('Error sending WhatsApp messages:', apiError.response?.data || apiError);
      return { 
        text: t.booking.trainDetails.invalidCoach
      };
    }
  } catch (error) {
    console.error('Error preparing seat layout:', error);
    return { 
      text: t.booking.trainDetails.invalidCoach
    };
  }
};

const resetSeatSelection = (context) => {
  delete context.booking.selectedCoach;
  delete context.booking.seatLayout;
  delete context.booking.coachType;
  delete context.booking.selectedSeats;
  context.step = 'select_coach';
  return context;
};

const handleSeatSelection = async (context, seatInput, t) => {
  try {
    // Get the selected coach data
    const coach = context.booking.selectedCoach;
    if (!coach || !coach.seats) {
      return {
        text: t.booking.trainDetails.invalidCoach
      };
    }

    // Parse the seat input (e.g., "C62" -> column: "C", seatNo: "62")
    const match = seatInput.match(/^([A-E])(\d+)$/i);
    if (!match) {
      return {
        text: t.booking.seatSelection.invalidFormat
      };
    }

    const [, columnDescription, newSeatNo] = match;
    
    // Find the seat in the coach
    const selectedSeat = coach.seats.find(seat => 
      seat.columnDescription === columnDescription.toUpperCase() &&
      seat.newSeatNo === newSeatNo &&
      seat.seatTypeId === 39
    );

    if (!selectedSeat) {
      return {
        text: t.booking.seatSelection.invalidSeat
      };
    }

    if (!selectedSeat.isAvailable) {
      return {
        text: t.booking.seatSelection.seatTaken
      };
    }

    try {
      console.log({
        tripsTimeTableTrainSetId: context.booking.selectedTrain.id,
        trainSetRailwayCarId: coach.id,
        seatId: selectedSeat.id,
        key: null,
        isForward: true,
        boardingStationId: context.booking.fromId,
        landingStationId: context.booking.toId,
        luggageId: 5
      });
      // Create booked seat
      const bookSeatResponse = await axios.post(
        'https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Ticket/CreateBookedSeat',
        {
          tripsTimeTableTrainSetId: context.booking.selectedTrain.id,
          trainSetRailwayCarId: coach.id,
          seatId: selectedSeat.id,
          key: null,
          isForward: true,
          boardingStationId: context.booking.fromId,
          landingStationId: context.booking.toId,
          luggageId: 5
        },
        {
          headers: {
            'accept': 'application/json, text/plain, */*',
            'accept-language': 'en-US',
            'access-control-allow-origin': '*',
            'authorization': `Bearer ${context.userData.token}`,
            'content-md5': 'dbb88d37fd3db261288a96d29429537e',
            'content-type': 'application/json',
            'customheaderparam': '102.64.68.206'
          }
        }
      );

      if (bookSeatResponse.data.code === 200) {
        //context.booking.selectedTrain.trainSetRailwayCars.find(car => car.orderNo === coach.id).emptySeats--;
        // Get price information
        const priceResponse = await axios.post(
          'https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/RouteStationPrice/GetPrice',
          {
            railwayCarTypeId: context.booking.selectedCoach.railwayCarTypeId,
            boardingStationId: context.booking.fromId,//
            landingStationId: context.booking.toId,//
            routeId: context.booking.routeId,
            ticketTypeId: 4,//
            direction: 0,//
            isForward: true,//
            passengerIndex: 0,//
            luggageTypeId: 5//
          },
          {
            headers: {
              'accept': 'application/json, text/plain, */*',
              'accept-language': 'en-US',
              'access-control-allow-origin': '*',
              'authorization': `Bearer ${context.userData.token}`,
              'content-md5': 'dbb88d37fd3db261288a96d29429537e',
              'content-type': 'application/json',
              'customheaderparam': '102.64.68.206'
            }
          }
        );

        // Store the complete seat details in context
        context.booking.selectedSeat = {
          id: selectedSeat.id,
          seatNo: `${selectedSeat.columnDescription}${selectedSeat.newSeatNo}`,
          position: `${selectedSeat.columnDescription}${selectedSeat.rowDescription}`,
          row: selectedSeat.row,
          column: selectedSeat.column,
          columnDescription: selectedSeat.columnDescription,
          rowDescription: selectedSeat.rowDescription,
          isAvailable: selectedSeat.isAvailable,
          seatTypeId: selectedSeat.seatTypeId,
          seatTypeCode: selectedSeat.seatTypeCode,
          rotation: selectedSeat.rotation,
          newSeatNo: selectedSeat.newSeatNo,
          bookingKey: bookSeatResponse.data.data,
          price: priceResponse.data.data.formattedPrice
        };

        // Return interactive message with booking confirmation
    return {
      interactive: {
        type: "button",
        header: {
          type: "text",
          text: t.booking.seatSelection.confirmHeader
        },
        body: {
              text: t.booking.seatSelection.confirmBody
                .replace('{coach}', coach.orderNo)
                .replace('{seat}', context.booking.selectedSeat.seatNo)
                .replace('{position}', context.booking.selectedSeat.position)
                .replace('{price}', context.booking.selectedSeat.price) + 
                "\n\n" + t.booking.seatSelection.confirmPrompt
        },
        action: {
          buttons: [
            {
              type: "reply",
              reply: {
                    id: "confirm_seat",
                title: t.booking.confirm
              }
            },
            {
              type: "reply",
              reply: {
                    id: "change_seat",
                    title: t.booking.seatSelection.changeSeat
              }
            }
          ]
        }
      }
    };
      } else {
  return {
          text: t.booking.seatSelection.bookingError
        };
      }
    } catch (error) {
      console.error('Error in seat booking:', error);
    return {
        text: t.booking.seatSelection.bookingError
    };
    }
  } catch (error) {
    console.error('Error in seat selection:', error);
    return {
      text: t.booking.seatSelection.invalidSeat
    };
  }
};

// Function to get conversation state from file
async function getConversationState(userId) {
  try {
    const userFilePath = path.join(__dirname, 'states', `${userId}.json`);
    const data = await fs.readFile(userFilePath, 'utf8');
    return JSON.parse(data);
  } catch (error) {
    // If file doesn't exist or other error, return initial state
    return {
      step: 'language_selection',
      expectedAction: 'select_language'
    };
  }
}

// Function to save conversation state to file
async function saveConversationState(userId, state) {
  try {
    const statesDir = path.join(__dirname, 'states');
    // Create states directory if it doesn't exist
    await fs.mkdir(statesDir, { recursive: true });
    
    const userFilePath = path.join(statesDir, `${userId}.json`);
    await fs.writeFile(userFilePath, JSON.stringify(state, null, 2));
  } catch (error) {
    console.error(`Error saving state for user ${userId}:`, error);
  }
}

// Function to check if user is authenticated
async function isUserAuthenticated(userId) {
  try {
    const state = await getConversationState(userId);
    return state.isAuthenticated === true;
  } catch (error) {
    return false;
  }
}

// Function to handle OTP verification
async function handleOTPVerification(text, context, userId) {
  if (!context.otpPending) {
    return false;
  }

  // Handle resend request
  if (text.toLowerCase() === 'resend') {
    const phoneNumber = userId.replace("whatsapp:", "");
    const otpResult = await initiateOTPRequest(userId, phoneNumber);
    if (otpResult.success) {
      // Store the key for verification
      context.otpKey = otpResult.key;
      await saveConversationState(userId, context);
      return {
        text: "🔄 New OTP has been sent to your phone. Please enter the 6-digit code."
      };
    } else {
      return {
        text: "❌ Failed to resend OTP. Please try again later."
      };
    }
  }

  // Verify OTP
  if (text.length === 6 && /^\d+$/.test(text)) {
    try {
      const otpRequest = new OTPRequest();
      const verificationResult = await otpRequest.verifyOTP(context.otpKey, text);

      if (verificationResult.success) {
        // Store user data in context
        context.isAuthenticated = true;
        context.otpPending = false;
        context.userData = verificationResult.userData;
        context.step = 'language_selection';
        await saveConversationState(userId, context);
        
        const fullName = verificationResult.userData.fullName || verificationResult.userData.user;
        
        // Return the response directly without throwing
        return {
          text: `✅ Authentication successful!\nWelcome ${fullName} 👋\n\nPlease select your preferred language to continue:`,
          interactive: {
            type: "button",
            header: {
              type: "image",
              image: {
                link: "https://test.zhuzh.app/uploads/1736885836560.jpg"
              }
            },
            body: {
              text: `Karibu *${fullName}*\n\nNunua tiketi zako kwa urahisi na haraka`
            },
            footer: {
              text: "Choose Language / Chagua Lugha"
            },
            action: {
              buttons: [
                {
                  type: "reply",
                  reply: {
                    id: "lang_en",
                    title: "English 🇬🇧"
                  }
                },
                {
                  type: "reply",
                  reply: {
                    id: "lang_sw",
                    title: "Kiswahili 🇹🇿"
                  }
                }
              ]
            }
          }
        };
      } else {
        return {
          text: "❌ Invalid OTP code. Please try again or type 'resend' for a new code."
        };
      }
    } catch (error) {
      console.error('OTP verification error:', error);
      return {
        text: "❌ Error verifying OTP. Please try again or type 'resend' for a new code."
      };
    }
  }
  return {
    text: "❌ Invalid OTP format. Please enter the 6-digit code sent to your phone or type 'resend' for a new code."
  };
}

// Function to initiate OTP request
async function initiateOTPRequest(userId, phoneNumber) {
  try {
    const otpRequest = new OTPRequest();
    const requestData = {
      phone: phoneNumber
    };

    console.log("OTP Request Data:", requestData);
    const response = await otpRequest.requestOneTimePassword(requestData);
    
    if (response.success) {
      return {
        success: true,
        message: 'OTP sent successfully',
        key: response.key
      };
    } else {
      console.error('OTP request failed:', response);
      return { 
        success: false, 
        message: response.message || 'Failed to send OTP'
      };
    }
  } catch (error) {
    console.error('Error in OTP request:', error);
    return { 
      success: false, 
      message: 'Error processing OTP request'
    };
  }
}

// Update textQuery to use file-based state management
const textQuery = async (text, userId, type, interactiveData, profileName) => {
  try {
    console.log(`Processing ${type} message from user ${userId}`);
    console.log('Message content:', text);
    if (interactiveData) {
      console.log('Interactive data:', interactiveData);
    }

    // Get state from file instead of Map
    let context = await getConversationState(userId);
    console.log('Current user state:', context);

    let response = {
      text: null,
      interactive: null
    };

    // Check authentication status
    if (!context.isAuthenticated) {
      try {
        // If OTP is pending, check if this is the OTP verification
        if (context.otpPending) {
          const otpResponse = await handleOTPVerification(text, context, userId);
          return otpResponse;
        }

        // Initialize OTP request
        const phoneNumber = userId.replace("whatsapp:", "");
        const otpResult = await initiateOTPRequest(userId, phoneNumber);
        
        if (otpResult.success) {
          context.otpPending = true;
          context.otpKey = otpResult.key;
          await saveConversationState(userId, context);
          return {
            text: "🔐 Please verify your phone number. Enter the 6-digit OTP code sent to your phone.\n\nType 'resend' if you didn't receive the code."
          };
        } else {
          // Don't set otpPending if the request failed
          return {
            text: `❌ ${otpResult.message}. Please try again later or type 'menu' to start over.`
          };
        }
      } catch (error) {
        console.error('Error in authentication flow:', error);
        return {
          text: "❌ An error occurred during authentication. Please try again later or type 'menu' to start over."
        };
      }
    }

    // Handle text messages based on current step
    if (type === 'text' && !interactiveData) {
      console.log('Processing text message in step:', context.step);
      
      switch (context.step) {
        case 'select_coach':
        case 'select_seat': {
          const result = await handleSeatSelectionProcess(context, text, userId, type, interactiveData);
          // If result is null, return without sending any message (messages already sent)
          if (result === null) {
            return { text: null };
          }
          await saveConversationState(userId, context);
          return result;
        }
        
        case 'departure_date': {
          if (!isValidDate(text)) {
            response.text = translations[context.language].booking.invalidDate;
          } else {
            context.booking.departureDate = text;
            if (context.booking.journeyType === 'return') {
              context.step = 'return_date';
              context.expectedAction = 'enter_return_date';
              response.text = translations[context.language].booking.returnDate;
            } else {
              context.step = 'passenger_count';
              context.expectedAction = 'enter_passenger_count';
              response.text = translations[context.language].booking.passengerCount;
            }
          }
          await saveConversationState(userId, context);
          return response;
        }

        case 'passenger_count': {
          const count = parseInt(text);
          if (isNaN(count) || count < 1) {
            response.text = translations[context.language].booking.passengerCount;
          } else {
            context.booking.passengerCount = count;
            context.booking.passengers = [];
            context.step = 'passenger_names';
            context.expectedAction = 'enter_passenger_name';
            context.currentPassenger = 1;
            response.text = `${translations[context.language].booking.enterName} ${context.currentPassenger.toString()}`;
          }
          await saveConversationState(userId, context);
          return response;
        }

        case 'passenger_names': {
          if (!context.booking?.passengerCount) {
            context.step = 'passenger_count';
            response.text = translations[context.language].booking.passengerCount;
            await saveConversationState(userId, context);
            return response;
          }

          if (!isValidName(text)) {
            response.text = translations[context.language].booking.invalidName;
            await saveConversationState(userId, context);
            return response;
          }

          if (!context.booking.passengers) {
            context.booking.passengers = [];
          }
          
          context.booking.passengers.push(text);
          
          if (context.booking.passengers.length < context.booking.passengerCount) {
            context.currentPassenger = context.booking.passengers.length + 1;
            response.text = `${translations[context.language].booking.enterName} ${context.currentPassenger.toString()}`;
          } else {
            delete context.currentPassenger;  // Remove currentPassenger when done
            context.step = 'confirm_booking';
            response.interactive = interactiveMessages.bookingSummary(
              context.language,
              context.booking
            );
          }
          await saveConversationState(userId, context);
          return response;
        }

        default: {
          if (!context.language) {
            context.step = 'language_selection';
            response.interactive = interactiveMessages.languageSelection;
          } else {
            response.text = translations[context.language].mainMenu.title;
            response.interactive = interactiveMessages.mainMenu(context.language);
          }
          await saveConversationState(userId, context);
          return response;
        }
      }
    }

    // Check for pending message from previous image send
    if (context.pendingMessage) {
      const message = context.pendingMessage;
      delete context.pendingMessage;
      await saveConversationState(userId, context);
      return {
        messaging_product: "whatsapp",
        recipient_type: "individual",
        to: userId,
        type: "text",
        text: {
          body: message
        }
      };
    }

    // If no language is set and not selecting language, show language selection
    if (!context.language && context.step !== 'language_selection') {
      context.step = 'language_selection';
      response.interactive = interactiveMessages.languageSelection;
      await saveConversationState(userId, context);
      return response;
    }

    // Handle interactive responses first
    if (type === 'interactive' || type === 'trigger') {
      const buttonId = interactiveData.id;
      console.log('Button/Trigger ID:', buttonId);

      // Get translations for current language
      const t = translations[context.language];
      
      // Handle confirm seat button
      if (buttonId === 'confirm_seat') {
        try {
          console.log('Booking data:', context.booking);
          console.log('User data:', context.userData);

          // Prepare user data with default values
          const ticketUserData = {
            ...context.userData,
            identityNum: "0",
            nationalityId: 1,
            mail: context.userData.user
          };

          // Create ticket
          const ticketResponse = await createTicket(context.booking, ticketUserData);
          if (!ticketResponse.ok) {
            throw new Error('Failed to create ticket');
          }

          // Create bill
          const billResponse = await createTicketBill(ticketResponse, {
            ...context.userData,
            mail: context.userData.user // Ensure email is set using user field
          }, parseInt(context.booking.selectedSeat.price.replace("TZS ", "").replace(",", "").replace(".00", "")));
          if (!billResponse.ok) {
            throw new Error('Failed to create bill');
          }

          // Get control number
          const controlResponse = await getControlNumber(billResponse.data.billId, context.userData);
          console.log("Control response:", controlResponse);
          if (!controlResponse.ok) {
            throw new Error('Failed to get control number');
          }

          // Generate payment instructions image
          const canvas = await createPaymentInstructionsImage(
            controlResponse.data,
            parseInt(context.booking.selectedSeat.price.replace("TZS ", "").replace(",", "").replace(".00", "")),
            context.language
          );

          // Convert canvas to base64
          const base64Image = canvas.toDataURL().replace(/^data:image\/png;base64,/, '');

          // Upload image to WhatsApp
          const mediaId = await uploadMediaToWhatsApp(base64Image);

          // Send confirmation message
          await axios.post(
            `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
            {
              messaging_product: "whatsapp",
              recipient_type: "individual",
              to: userId,
              type: "text",
              text: {
                body: context.language === 'sw' ? 
                  `✅ Tiketi imetengenezwa!\n\nNamba ya malipo: ${controlResponse.data}\n\n⚠️ Tafadhali fanya malipo ndani ya dakika 45, vinginevyo kiti kitakuwa wazi kwa abiria wengine.\n\nTafadhali fuata maelekezo ya malipo kwenye picha inayofuata.` :
                  `✅ Ticket created!\n\nControl Number: ${controlResponse.data}\n\n⚠️ Please make payment within 45 minutes, otherwise the seat will be released for other passengers.\n\nPlease follow the payment instructions in the next image.`
              }
            },
            {
              headers: {
                'Authorization': `Bearer ${whatsapp_token}`,
                'Content-Type': 'application/json'
              }
            }
          );

          // Send payment instructions image
          await axios.post(
            `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
            {
              messaging_product: "whatsapp",
              recipient_type: "individual",
              to: userId,
              type: "image",
              image: {
                id: mediaId
              }
            },
            {
              headers: {
                'Authorization': `Bearer ${whatsapp_token}`,
                'Content-Type': 'application/json'
              }
            }
          );

          // Update context
          context.step = 'payment_pending';
          context.booking.billId = billResponse.data.billId;
          context.booking.controlNumber = controlResponse.data;
          await saveConversationState(userId, context);

          return { text: null }; // Return null to prevent default message

        } catch (error) {
          console.error('Error in ticket creation flow:', error);
          return {
            text: context.language === 'sw' ?
              "❌ Samahani, kuna hitilafu. Tafadhali jaribu tena baadae. andika ## kuchagua behewa tena" :
              "❌ Sorry, there was an error. Please try again later. type ## to see coach list"
          };
        }
      }
      
      // Handle change seat button
      if (buttonId === 'change_seat') {
        const coach = context.booking.selectedCoach;
        if (!coach) {
          return {
            text: t.booking.trainDetails.invalidCoach
          };
        }

        try {
          // Cancel previous seat booking if exists
          if (context.booking.selectedSeat?.bookingKey) {
            const response = await axios.get(
              `https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Ticket/DeleteBookedSeat/${context.booking.selectedSeat.bookingKey}`,
              {
                headers: {
                  'accept': 'application/json, text/plain, */*',
                  'accept-language': 'en-US',
                  'access-control-allow-origin': '*',
                  'authorization': `Bearer ${context.userData.token}`,
                  'content-md5': 'dbb88d37fd3db261288a96d29429537e',
                  'content-type': 'application/json',
                  'customheaderparam': '102.64.68.206'
                }
              }
            );
            console.log('Seat booking canceled:', response.data);
            // Clear selected seat from context
            delete context.booking.selectedSeat;
            await saveConversationState(userId, context);
          }

          // Re-use the coach selection handler to show the seat layout again
          const result = await handleCoachSelection(context, coach.orderNo, userId, t);
          await saveConversationState(userId, context);
          return result;
        } catch (error) {
          console.error('Error canceling seat booking:', error);
          return {
            text: t.booking.seatSelection.bookingError
          };
        }
      }
      
      // Language selection trigger
      if (buttonId === 'trigger_language') {
        context.step = 'language_selection';
        // Clear booking data
        delete context.booking;
        delete context.currentPassenger;
        response.interactive = interactiveMessages.languageSelection;
        await saveConversationState(userId, context);
        return response;
      }
      
      // Menu trigger
      if (buttonId === 'trigger_menu') {
        if (!context.language) {
          response.text = "Please select your language first / Tafadhali chagua lugha yako kwanza";
          response.interactive = interactiveMessages.languageSelection;
          context.step = 'language_selection';
        } else {
          context.step = 'main_menu';
          // Clear booking data
          delete context.booking;
          delete context.currentPassenger;
          response.interactive = interactiveMessages.mainMenu(context.language);
        }
        await saveConversationState(userId, context);
        return response;
      }

      // Language selection
      if (buttonId.startsWith('lang_')) {
        const language = buttonId.split('_')[1];
        console.log('Selected language:', language);
        context.language = language;
        context.step = 'main_menu';
        context.expectedAction = 'select_menu_option';
        // Clear booking data
        delete context.booking;
        delete context.currentPassenger;
        response.interactive = interactiveMessages.mainMenu(language);
        await saveConversationState(userId, context);
        return response;
      }

      // For all other interactive responses, ensure language is set
      if (!context.language) {
        context.step = 'language_selection';
        response.interactive = interactiveMessages.languageSelection;
        await saveConversationState(userId, context);
        return response;
      }

      // Main menu options
      else if (buttonId === 'book_ticket') {
        console.log('Starting booking process...');
        context.step = 'select_from';
        context.expectedAction = 'select_station_from';
        context.booking = {};
        response.interactive = interactiveMessages.stationList(context.language || 'en', 'from');
        await saveConversationState(userId, context);
        return response;
      }
      // Handle talk to agent option
      else if (buttonId === 'talk_to_agent') {
        try {
          // First send the SGR logo image
          await axios.post(
            `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
            {
              messaging_product: "whatsapp",
              recipient_type: "individual",
              to: userId,
              type: "image",
              image: {
                link: "https://test.zhuzh.app/uploads/1736885836560.jpg",
                caption: context.language === 'sw' ? 
                  "Karibu kwenye Huduma za Wateja wa SGR" :
                  "Welcome to SGR Customer Care"
              }
            },
            {
              headers: {
                'Authorization': `Bearer ${whatsapp_token}`,
                'Content-Type': 'application/json'
              }
            }
          );

          // Then send contact card using Graph API
          await axios.post(
            `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
            {
              messaging_product: "whatsapp",
              recipient_type: "individual",
              to: userId,
              type: "contacts",
              contacts: [{
                name: {
                  first_name: "SGR",
                  formatted_name: "SGR Customer Care"
                },
                phones: [{
                  phone: "0800110042",
                  type: "MAIN"
                }]
              }]
            },
            {
              headers: {
                'Authorization': `Bearer ${whatsapp_token}`,
                'Content-Type': 'application/json'
              }
            }
          );

          // Send follow-up message
          response.text = context.language === 'sw' ? 
            "Asante kwa kuwasiliana nasi.\n\nTumekutumia namba ya mawasiliano ya wakala wetu.\n\nUnaweza:\n- Piga simu moja kwa moja\n- Au subiri wakala wetu atakujibu hivi karibuni\n\nUnaweza kutuma 'menu' wakati wowote kurudi kwenye menyu kuu." :
            "Thank you for contacting us.\n\nWe have sent you our agent's contact information.\n\nYou can:\n- Call directly\n- Or wait for our agent to respond shortly\n\nYou can send 'menu' at any time to return to the main menu.";
          
          context.step = 'talking_to_agent';
          await saveConversationState(userId, context);
          return response;
        } catch (error) {
          console.error('Error sending contact:', error.response?.data || error.message);
          response.text = context.language === 'sw' ?
            "Samahani, kuna hitilafu. Tafadhali jaribu tena baadae au tuma neno 'menu' kurudi kwenye menyu kuu." :
            "Sorry, there was an error. Please try again later or send 'menu' to return to the main menu.";
          return response;
        }
      }
      // Handle my tickets option
      else if (buttonId === 'my_tickets') {
        console.log('Checking tickets...');
        try {
          // First send no tickets message
          await axios.post(
            `https://graph.facebook.com/v20.0/${whatsapp_id}/messages`,
            {
              messaging_product: "whatsapp",
              recipient_type: "individual",
              to: userId,
              type: "text",
              text: {
                body: translations[context.language].tickets.noTickets
              }
            },
            {
              headers: {
                'Authorization': `Bearer ${whatsapp_token}`,
                'Content-Type': 'application/json'
              }
            }
          );

          // Then return main menu
          context.step = 'main_menu';
          return {
            interactive: interactiveMessages.mainMenu(context.language)
          };
        } catch (error) {
          console.error('Error sending no tickets message:', error.response?.data || error.message);
          return {
            text: context.language === 'sw' ?
              "Samahani, kuna hitilafu. Tafadhali jaribu tena baadae." :
              "Sorry, there was an error. Please try again later."
          };
        }
      }
      // Station selection with IDs
      else if (buttonId.startsWith('from_')) {
        console.log('From station selected:', buttonId);
        const stationKey = buttonId.split('from_')[1];
        context.booking.from = stations.find(s => s.toLowerCase().replace(/\s+/g, '_') === stationKey);
        context.booking.fromId = stationIds[stationKey];
        context.step = 'select_to';
        context.expectedAction = 'select_station_to';
        response.interactive = interactiveMessages.stationList(context.language || 'en', 'to', context.booking.from);
        await saveConversationState(userId, context);
        return response;
      }
      else if (buttonId.startsWith('to_')) {
        console.log('To station selected:', buttonId);
        const stationKey = buttonId.split('to_')[1];
        context.booking.to = stations.find(s => s.toLowerCase().replace(/\s+/g, '_') === stationKey);
        context.booking.toId = stationIds[stationKey];
        context.step = 'select_journey_type';
        context.expectedAction = 'select_journey_type';
        response.interactive = interactiveMessages.journeyType(context.language || 'en');
        await saveConversationState(userId, context);
        return response;
      }
      else if (buttonId.startsWith('journey_')) {
        const journeyType = buttonId.split('journey_')[1];
        context.booking.journeyType = journeyType;
        context.step = 'departure_date';
        context.expectedAction = 'enter_departure_date';
        response.text = translations[context.language || 'en'].booking.departureDate;
        await saveConversationState(userId, context);
        return response;
      }
      // Handle booking confirmation/cancellation
      else if (buttonId === 'booking_confirm') {
        context.step = 'searching_trains';
        response.text = translations[context.language].booking.searchingTrains;
        
        try {
          // Search for available trains
          const trainData = await searchTrips(context.booking);
          console.log('Train search response:', trainData);
          
          if (!trainData.data || trainData.data.length === 0) {
            response.text = translations[context.language].booking.noTrains;
            return response;
          }

          // Store the train data in context for later use
          context.trainData = trainData.data;
          console.log('Stored train data in context:', context.trainData);

          // Format train list
          const sections = formatTrainList(trainData.data, context.language, translations);
          response.interactive = interactiveMessages.trainList(
            context.language,
            context.booking,
            sections
          );
          context.step = 'select_train';
        } catch (error) {
          console.error('Error searching trains:', error);
          response.text = translations[context.language].booking.searchError;
        }
        
        await saveConversationState(userId, context);
        return response;
      }
      else if (buttonId === 'booking_cancel') {
        context.step = 'main_menu';
        response.interactive = interactiveMessages.mainMenu(context.language);
        await saveConversationState(userId, context);
        return response;
      }
    }

    // For all non-interactive responses, ensure language is set
    if (!context.language && context.step !== 'language_selection') {
      context.step = 'language_selection';
      response.interactive = interactiveMessages.languageSelection;
      await saveConversationState(userId, context);
      return response;
    }

    // Remove all language fallbacks in the code
    const userLang = context.language;
    if (!userLang) {
      context.step = 'language_selection';
      response.interactive = interactiveMessages.languageSelection;
      await saveConversationState(userId, context);
      return response;
    }

    // Update all translations[context.language || 'en'] to translations[context.language]
    const t = translations[context.language];

    // If not interactive or no specific handler, handle based on step
    switch (context.step) {
      case 'language_selection':
        const fullName = context.userData?.fullName || profileName || "Customer";
        response.interactive = {
          type: "button",
          header: {
            type: "image",
            image: {
              link: "https://test.zhuzh.app/uploads/1736885836560.jpg"
            }
          },
          body: {
            text: `Karibu *${fullName}*\n\nNunua tiketi zako kwa urahisi na haraka`
          },
          footer: {
            text: "Choose Language / Chagua Lugha"
          },
          action: {
            buttons: [
              {
                type: "reply",
                reply: {
                  id: "lang_en",
                  title: "English 🇬🇧"
                }
              },
              {
                type: "reply",
                reply: {
                  id: "lang_sw",
                  title: "Kiswahili 🇹🇿"
                }
              }
            ]
          }
        };
        break;

      case 'main_menu':
        response.interactive = interactiveMessages.mainMenu(context.language || 'en');
        break;

      case 'passenger_names':
        if (!isValidName(text)) {
          response.text = translations[context.language].booking.invalidName;
          return response;
        }
        context.booking.passengers.push(text);
        if (context.booking.passengers.length < context.booking.passengerCount) {
          context.currentPassenger++;
          response.text = `${translations[context.language].booking.enterName} ${context.currentPassenger.toString()}`;
        } else {
          context.step = 'confirm_booking';
          response.interactive = interactiveMessages.bookingSummary(
            context.language,
            context.booking
          );
        }
        break;

      default:
        // Only show main menu if we're not in a specific step
        if (!context.step || context.step === 'main_menu') {
          response.interactive = interactiveMessages.mainMenu(context.language || 'en');
        }
    }

    // Handle train selection
    if (type === 'interactive' && interactiveData?.id?.startsWith('train_')) {
      try {
        const trainId = interactiveData.id.split('_')[1];
        console.log('Selected train ID:', trainId);
        console.log('Available train data:', context.trainData);
        
        if (!context.language) {
          context.step = 'language_selection';
          response.interactive = interactiveMessages.languageSelection;
          await saveConversationState(userId, context);
          return response;
        }

        const t = translations[context.language].booking.trainDetails;

        if (!context.booking?.fromId || !context.booking?.toId) {
          response.text = translations[context.language].booking.missingInfo;
          context.step = 'main_menu';
          await saveConversationState(userId, context);
          return response;
        }

        // Get train details
        const trainDetails = await getTrainDetails(context.booking.fromId, context.booking.toId, trainId);
          
          if (!trainDetails?.data) {
            response.text = translations[context.language].booking.noTrains;
            context.step = 'main_menu';
            await saveConversationState(userId, context);
            return response;
          }

          const train = trainDetails.data;
        context.booking.selectedTrain = train;

        // Get route information from stored train data
        if (context.trainData) {
          const selectedTrip = context.trainData.find(route => route.tripTimeTableTrainSetId.toString() === trainId);
          console.log('Selected trip:', selectedTrip);
          
          if (selectedTrip) {
            context.booking.tripsNo = selectedTrip.tripsNo;
            context.booking.routeId = selectedTrip.routeId;
            context.booking.tripTimeTableTrainSetId = selectedTrip.tripTimeTableTrainSetId;
            context.booking.tripId = selectedTrip.tripId;
          }
        }

          let message = `${t.header}\n\n`;
          message += t.trainInfo
          .replace('{name}', train.name || t.defaultTrainName)
            .replace('{no}', train.id || trainId)
            .replace('{type}', train.trainType || t.defaultTrainType);
          message += "\n\n";
          message += `${t.selectCar}\n\n`;

        const cars = (train.trainSetRailwayCars || []).sort((a, b) => a.orderNo - b.orderNo);
        if (cars.length > 0) {
          context.booking.railwayCarTypeId = cars[0].railwayCarTypeId;
        }

          if (cars.length > 0) {
            cars.forEach(car => {
              const windowSeats = car.seats ? car.seats.filter(s => 
                s.seatTypeId === 39 && 
                s.isAvailable && 
                ((car.name.includes("ECB") && (s.column === 1 || s.column === 5)) || 
                 (!car.name.includes("ECB") && s.column === 4))
              ).length : 0;

              message += `${t.carInfo
                .replace('{orderNo}', car.orderNo)
              .replace('{type}', car.name || t.defaultCarName.replace('{no}', car.orderNo))
                .replace('{empty}', Math.max(0, car.emptySeats || 0))}\n`;
              message += t.windowSeats.replace('{count}', windowSeats) + '\n';
              message += `───────────\n`;
            });
            message += "\n" + t.enterCoachPrompt;
          } else {
            message += t.noCoaches;
          }

          response.text = message;
          context.step = 'select_coach';
          delete response.interactive;
          await saveConversationState(userId, context);
          return response;

        } catch (apiError) {
          console.error('API Error details:', apiError.response?.data || apiError.message);
          // Check if it's a specific API error
          if (apiError.response?.status === 500) {
            response.text = "Sorry, the train service is temporarily unavailable. Please try again in a few minutes.";
          } else {
            response.text = translations[context.language].booking.searchError;
          }
        context.step = 'main_menu';
        await saveConversationState(userId, context);
        return response;
      }
    }

    return response;
  } catch (error) {
    console.error('Error processing message:', error);
    return {
      text: "Sorry, there was an error processing your request.\n\nYou can:\n- Type 'menu' to see the main menu\n- Type 'language' or 'lugha' to change language",
      interactive: null
    };
  }
};

module.exports = {
  textQuery
};