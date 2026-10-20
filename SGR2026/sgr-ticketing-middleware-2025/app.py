import sys
import os
import asyncio
from datetime import datetime
from PyQt6.QtWidgets import (
    QApplication, QMainWindow, QMessageBox, 
    QTableWidgetItem, QHeaderView, QGraphicsScene,
    QGraphicsPixmapItem, QGraphicsView, QSplashScreen
)
from PyQt6.QtCore import QDate, Qt, QTimer
from PyQt6.QtGui import QPixmap, QPainter, QColor, QImage, QTransform, QPen, QBrush
from PyQt6 import uic
from sgr_api_client import SGRClient
from logger import logger  # Import logger
from cache import SessionCache, create_db_and_tables

class SplashScreen(QSplashScreen):
    def __init__(self):
        super().__init__(QPixmap("train_seat_map_with_labels.png").scaled(0, 0, Qt.AspectRatioMode.KeepAspectRatio))
        self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint)
        self.setWindowFlag(Qt.WindowType.FramelessWindowHint)
        self.setEnabled(False)
        
    def show_message(self, message):
        self.showMessage(message, Qt.AlignmentFlag.AlignBottom | Qt.AlignmentFlag.AlignCenter, QColor(Qt.GlobalColor.white))

class MainWindow(QMainWindow):
    def __init__(self, splash=None):
        super().__init__()
        self.splash = splash
        
        if self.splash:
            self.splash.show_message("Loading UI...")
        # Load the UI
        uic.loadUi('form.ui', self)
        
        if self.splash:
            self.splash.show_message("Initializing API client...")
        # Initialize the API client
        self.client = SGRClient()
        self.current_trip = None
        self.current_session = None
        self.current_seats = []
        self.selected_seats = set()
        
        if self.splash:
            self.splash.show_message("Loading seat images...")
        # Load seat images
        self.seat_available = QPixmap("seat-available.png")
        self.seat_occupied = QPixmap("seat-occupied.png")
        self.seat_selected = QPixmap("seat-1.png")
        self.seat_map_bg = QPixmap("train_seat_map_with_labels.png")
        
        # Create scene for seat map
        self.scene = QGraphicsScene(self)
        self.seatMapView.setScene(self.scene)
        
        if self.splash:
            self.splash.show_message("Setting up UI...")
        # Setup UI elements
        self.setup_ui()
        
        # Connect signals
        self.connect_signals()
        
        if self.splash:
            self.splash.show_message("Loading cached data...")
        # Initialize data and load cache
        asyncio.run(self.initialize_data())

    def setup_ui(self):
        # Setup date edit
        self.travelDateEdit.setDate(QDate.currentDate())
        self.travelDateEdit.setMinimumDate(QDate.currentDate())
        
        # Setup tables
        self.tripsTable.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self.ticketsTable.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        
        # Disable booking tab initially
        self.tabWidget.setTabEnabled(1, False)
        
        # Disable buttons and groups initially
        self.bookButton.setEnabled(False)
        self.verifyOtpButton.setEnabled(False)
        self.passengerDetailsGroup.setEnabled(False)
        self.seatMapGroup.setEnabled(False)
        
        # Setup seat map view
        self.seatMapView.setRenderHint(QPainter.RenderHint.Antialiasing)
        self.seatMapView.setViewportUpdateMode(QGraphicsView.ViewportUpdateMode.FullViewportUpdate)
        self.seatMapView.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.seatMapView.setVerticalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        
        # Setup phone number handling
        self.phoneLineEdit.textChanged.connect(self.check_cached_session)
        
        # Setup seat map legend with descriptions
        legend_size = 24
        self.legendAvailable.setPixmap(self.seat_available.scaled(legend_size, legend_size, Qt.AspectRatioMode.KeepAspectRatio))
        self.legendAvailable.setToolTip("Green seats are available for selection")
        
        self.legendOccupied.setPixmap(self.seat_occupied.scaled(legend_size, legend_size, Qt.AspectRatioMode.KeepAspectRatio))
        self.legendOccupied.setToolTip("Red seats are already occupied")
        
        self.legendSelected.setPixmap(self.seat_selected.scaled(legend_size, legend_size, Qt.AspectRatioMode.KeepAspectRatio))
        self.legendSelected.setToolTip("Blue seats are your current selection")

    def check_cached_session(self):
        """Check if there's a cached session for the entered phone number"""
        try:
            phone = self.phoneLineEdit.text().strip()
            if not phone:
                return
                
            # Remove any non-digit characters
            phone = ''.join(filter(str.isdigit, phone))
            
            # Handle different phone number formats
            if phone.startswith('255'):  # Remove country code if present
                phone = phone[3:]
            elif phone.startswith('0'):  # Remove leading zero if present
                phone = phone[1:]
                
            if len(phone) == 9:  # Only check when we have a complete phone number
                session = SessionCache.get_active_session(phone)
                if session and session.access_token:
                    self.current_session = session
                    self.client.token = session.access_token
                    self.verifyOtpButton.setEnabled(False)
                    self.requestOtpButton.setEnabled(False)
                    self.seatMapGroup.setEnabled(True)
                    self.statusbar.showMessage("Using cached session")
                    
                    # If we have a current trip selected, load the seat map
                    if self.current_trip:
                        asyncio.run(self.load_seat_map())
                else:
                    # Reset UI if no valid session found
                    self.verifyOtpButton.setEnabled(False)
                    self.requestOtpButton.setEnabled(True)
                    self.seatMapGroup.setEnabled(False)
        except Exception as e:
            logger.error(f"Error checking cached session: {str(e)}")

    def connect_signals(self):
        # Connect button signals
        self.searchButton.clicked.connect(lambda: asyncio.run(self.search_trips()))
        self.requestOtpButton.clicked.connect(lambda: asyncio.run(self.request_otp()))
        self.verifyOtpButton.clicked.connect(lambda: asyncio.run(self.verify_otp()))
        self.bookButton.clicked.connect(lambda: asyncio.run(self.book_ticket()))
        self.refreshTicketsButton.clicked.connect(lambda: asyncio.run(self.refresh_tickets()))
        
        # Connect table signals
        self.tripsTable.itemSelectionChanged.connect(self.trip_selected)
        
        # Connect seat map signals
        self.seatMapView.mousePressEvent = self.handle_seat_click

    async def initialize_data(self):
        """Initialize application data and preload cache if available"""
        try:

            # Populate station dropdowns
            stations = {
                1: "Dar Es Salaam",
                2: "Pugu",
                3: "Soga",
                4: "Ruvu",
                5: "Ngerengere",
                6: "Morogoro",
                7: "Mkata",
                8: "Kilosa",
                10: "Igandu",
                11: "Dodoma"
            }
            
            self.fromComboBox.clear()
            self.toComboBox.clear()
            
            for id, name in stations.items():
                self.fromComboBox.addItem(name, id)
                self.toComboBox.addItem(name, id)

            # Check for existing session in cache
            if self.phoneLineEdit.text().strip():
                phone = self.phoneLineEdit.text().strip()
                phone = ''.join(filter(str.isdigit, phone))
                
                if phone.startswith('255'):
                    phone = phone[3:]
                elif phone.startswith('0'):
                    phone = phone[1:]
                    
                if len(phone) == 9:
                    session = SessionCache.get_active_session(phone)
                    if session and session.access_token:
                        self.current_session = session
                        self.client.token = session.access_token
                        
                        # If there's a cached trip, load it
                        if session.current_trip_id:
                            self.current_trip = session.current_trip_id
                            self.tabWidget.setTabEnabled(1, True)
                            self.seatMapGroup.setEnabled(True)
                            await self.load_seat_map()
                            self.statusbar.showMessage("Loaded cached session")
                            return

            self.statusbar.showMessage("Ready")
            
        except Exception as e:
            logger.error(f"Initialization error: {str(e)}")
            self.show_error(f"Initialization error: {str(e)}")

    async def search_trips(self):
        try:
            self.statusbar.showMessage("Searching for trips...")
            
            # Get search parameters
            from_station = self.fromComboBox.currentData()
            to_station = self.toComboBox.currentData()
            date = self.travelDateEdit.date().toPyDate()
            passengers = self.passengersSpinBox.value()
            
            # Search trips
            trips = await self.client.search_trips(
                boarding_station_id=from_station,
                landing_station_id=to_station,
                passenger_count=passengers
            )
            
            if trips and "data" in trips:
                # Clear and populate trips table
                self.tripsTable.setRowCount(0)
                for trip in trips["data"]:
                    row = self.tripsTable.rowCount()
                    self.tripsTable.insertRow(row)
                    
                    self.tripsTable.setItem(row, 0, QTableWidgetItem(str(trip["tripTimeTableTrainSetId"])))
                    self.tripsTable.setItem(row, 1, QTableWidgetItem(f"{trip['startTime']} - {trip['endTime']}"))
                    self.tripsTable.setItem(row, 2, QTableWidgetItem(f"{trip['tripsPrice']} {trip['tripsPriceCurrency']}"))
                
                self.statusbar.showMessage("Search completed")
            else:
                self.show_error("No trips found for the selected criteria")
        except Exception as e:
            self.show_error(f"Search error: {str(e)}")

    def trip_selected(self):
        selected_rows = self.tripsTable.selectionModel().selectedRows()
        if selected_rows:
            # Get the item from the first column (Trip ID) of the selected row
            trip_id_item = self.tripsTable.item(selected_rows[0].row(), 0)
            if trip_id_item:
                self.current_trip = int(trip_id_item.text())
                self.tabWidget.setTabEnabled(1, True)
                self.tabWidget.setCurrentIndex(1)
                
                # Check for existing valid session
                if self.phoneLineEdit.text().strip():
                    phone = ''.join(filter(str.isdigit, self.phoneLineEdit.text().strip()))
                    if phone.startswith('255'):
                        phone = phone[3:]
                    elif phone.startswith('0'):
                        phone = phone[1:]
                    
                    # Try to get active session
                    session = SessionCache.get_active_session(phone)
                    if session and session.access_token:
                        self.current_session = session
                        self.client.token = session.access_token
                        self.seatMapGroup.setEnabled(True)
                        asyncio.run(self.load_seat_map())
                        self.statusbar.showMessage("Using existing session")
                        return
        else:
            self.current_trip = None
            self.tabWidget.setTabEnabled(1, False)

    async def request_otp(self):
        try:
            phone = self.phoneLineEdit.text().strip()
            
            # Remove any non-digit characters
            phone = ''.join(filter(str.isdigit, phone))
            
            # Handle different phone number formats
            if phone.startswith('255'):  # Remove country code if present
                phone = phone[3:]
            elif phone.startswith('0'):  # Remove leading zero if present
                phone = phone[1:]
                
            # Check for existing valid session first
            session = SessionCache.get_active_session(phone)
            if session and session.access_token:
                self.current_session = session
                self.client.token = session.access_token
                self.verifyOtpButton.setEnabled(False)
                self.requestOtpButton.setEnabled(False)
                self.seatMapGroup.setEnabled(True)
                await self.load_seat_map()
                self.statusbar.showMessage("Using existing session")
                QMessageBox.information(self, "Success", "Using existing verified session")
                return
                
            if len(phone) != 9:
                self.show_error("Please enter a valid phone number (9 digits without country code)")
                return
            
            self.statusbar.showMessage("Requesting OTP...")
            result = await self.client.request_otp(phone)
            
            if result and "key" in result:
                # Create or update session cache
                session = SessionCache.get_by_phone(phone) or SessionCache(phone_number=phone)
                session.update(otp_key=result["key"])
                self.current_session = session
                
                self.statusbar.showMessage("OTP sent successfully")
                QMessageBox.information(self, "Success", "OTP has been sent to your phone")
                self.otpLineEdit.setFocus()  # Focus on OTP input field
                self.verifyOtpButton.setEnabled(True)  # Enable verify button
            else:
                self.show_error("Failed to send OTP. Please check your phone number and try again.")
                self.verifyOtpButton.setEnabled(False)
        except Exception as e:
            logger.error(f"OTP request error: {str(e)}")
            self.show_error(f"OTP request error: {str(e)}")
            self.verifyOtpButton.setEnabled(False)

    async def verify_otp(self):
        try:
            if not self.current_session or not self.current_session.otp_key:
                self.show_error("Please request OTP first")
                return
                
            otp = self.otpLineEdit.text().strip()
            if len(otp) != 6:
                self.show_error("Please enter a valid 6-digit OTP")
                return
                
            self.statusbar.showMessage("Verifying OTP...")
            result = await self.client.verify_otp(self.current_session.otp_key, otp)
            
            if result and isinstance(result, dict) and "token" in result:
                # Update session with access token
                self.current_session.update(
                    access_token=result["token"],
                    current_trip_id=self.current_trip
                )
                self.client.token = result["token"]  # Set token in client
                
                self.statusbar.showMessage("OTP verified successfully")
                QMessageBox.information(self, "Success", "OTP verified successfully")
                
                # Enable seat selection and load seats
                self.seatMapGroup.setEnabled(True)
                await self.load_seat_map()
            else:
                self.current_session.update(access_token=None)
                self.bookButton.setEnabled(False)
                self.passengerDetailsGroup.setEnabled(False)
                self.seatMapGroup.setEnabled(False)
                error_msg = "Invalid OTP. Please check the code and try again."
                self.show_error(error_msg)
                logger.error(f"OTP verification failed. Response: {result}")
        except Exception as e:
            logger.error(f"Exception during OTP verification: {str(e)}")
            self.show_error(f"OTP verification error: {str(e)}")
            self.current_session.update(access_token=None)
            self.bookButton.setEnabled(False)
            self.passengerDetailsGroup.setEnabled(False)
            self.seatMapGroup.setEnabled(False)

    async def load_seat_map(self):
        """Load and display the seat map with available seats"""
        try:
            if not self.current_session or not self.current_session.access_token:
                raise Exception("No active session. Please verify OTP first.")
            
            if not self.current_trip:
                raise Exception("No trip selected")

            # Clear existing scene
            self.scene.clear()
            
            # Define all image paths at the start
            base_path = os.path.dirname(__file__)
            image_paths = {
                'bg': os.path.join(base_path, "seat-pick-bg.png"),
                'available': os.path.join(base_path, "seat-available.png"),
                'occupied': os.path.join(base_path, "seat-occupied.png"),
                'selected': os.path.join(base_path, "seat-1.png"),
                'wc': os.path.join(base_path, "WC.png"),
                'luggage': os.path.join(base_path, "luggage.png")
            }
            
            # Load background
            if os.path.exists(image_paths['bg']):
                bg_pixmap = QPixmap(image_paths['bg'])
                if not bg_pixmap.isNull():
                    bg_item = QGraphicsPixmapItem(bg_pixmap.scaled(800, 400))
                    self.scene.addItem(bg_item)
            
            # Get station IDs from combo boxes
            boarding_station_id = self.fromComboBox.currentData()
            landing_station_id = self.toComboBox.currentData()
            
            # Get available seats with correct parameters
            available_seats = await self.client.get_available_seats(
                trip_id=self.current_trip,
                boarding_station_id=boarding_station_id,
                landing_station_id=landing_station_id
            )
            
            if not available_seats or "data" not in available_seats:
                raise Exception("Failed to load available seats")
                
            train_data = available_seats["data"]
            railway_cars = train_data.get("trainSetRailwayCars", [])
            
            if not railway_cars:
                raise Exception("No railway cars found")
                
            # Find the first car with available seats
            selected_car = None
            for car in railway_cars:
                if car.get("emptySeats", 0) > 0:
                    selected_car = car
                    break
                    
            if not selected_car:
                raise Exception("No available seats found in any car")
                
            self.current_seats = selected_car.get("seats", [])
            
            # Get car type and dimensions
            car_type = selected_car.get("railwayCarType", "Economy")
            row_count = selected_car.get("rowCount", 18)
            col_count = selected_car.get("columnCount", 6)
            
            # Layout configuration - adjusted for better spacing
            start_x = 150  # Increased left margin
            start_y = 80   # Increased top margin
            x_spacing = 50  # Wider spacing between seats
            y_spacing = 50  # Taller spacing between rows
            row_gap = 100   # Larger gap between facing seats
            
            self.seat_items = {}
            
            # Add WC icons at corners
            if os.path.exists(image_paths['wc']):
                wc_pixmap = QPixmap(image_paths['wc'])
                if not wc_pixmap.isNull():
                    wc_icon = wc_pixmap.scaled(40, 40, Qt.AspectRatioMode.KeepAspectRatio)
                    wc_positions = [
                        (50, 30),   # Top left
                        (700, 30),  # Top right
                        (50, 330),  # Bottom left
                        (700, 330)  # Bottom right
                    ]
                    for x, y in wc_positions:
                        wc_item = QGraphicsPixmapItem(wc_icon)
                        self.scene.addItem(wc_item)
                        wc_item.setPos(x, y)
            
            # Add side wall decorations
            wall_positions = [
                (80, 80),    # Left top
                (80, 180),   # Left middle
                (80, 280),   # Left bottom
                (670, 80),   # Right top
                (670, 180),  # Right middle
                (670, 280)   # Right bottom
            ]
            for x, y in wall_positions:
                pen = QPen(Qt.PenStyle.NoPen)
                brush = QBrush(QColor(200, 200, 200))
                self.scene.addRect(float(x), float(y), 10.0, 40.0, pen, brush)
            
            # Pre-load seat images
            seat_images = {
                'available': QPixmap(image_paths['available']) if os.path.exists(image_paths['available']) else None,
                'occupied': QPixmap(image_paths['occupied']) if os.path.exists(image_paths['occupied']) else None,
                'selected': QPixmap(image_paths['selected']) if os.path.exists(image_paths['selected']) else None
            }
            
            # Create seat layout
            for seat in self.current_seats:
                if not seat.get("columnDescription"):
                    continue
                    
                row = int(seat.get("rowDescription", "1"))
                col = ord(seat.get("columnDescription", "A")) - ord("A")
                
                # Calculate position with rotation and row gap
                rotation = seat.get("rotation", 0)
                if rotation == 180:
                    y = start_y + ((row_count - row) * y_spacing) + row_gap
                else:
                    y = start_y + ((row - 1) * y_spacing)
                    
                x = start_x + (col * x_spacing)
                
                is_available = seat.get("isAvailable", False)
                
                # Get appropriate seat image
                seat_img = seat_images['available'] if is_available else seat_images['occupied']
                if seat_img and not seat_img.isNull():
                    seat_img = seat_img.scaled(40, 40, Qt.AspectRatioMode.KeepAspectRatio)
                    seat_item = QGraphicsPixmapItem(seat_img)
                    
                    # Apply rotation if needed
                    if rotation:
                        center = seat_item.boundingRect().center()
                        transform = QTransform()
                        transform.translate(center.x(), center.y())
                        transform.rotate(rotation)
                        transform.translate(-center.x(), -center.y())
                        seat_item.setTransform(transform)
                    
                    self.scene.addItem(seat_item)
                    seat_item.setPos(x, y)
                    seat_item.setData(0, seat.get("id"))
                    seat_item.setData(1, is_available)
                    
                    if is_available:
                        seat_item.setAcceptHoverEvents(True)
                        seat_item.setFlag(QGraphicsPixmapItem.GraphicsItemFlag.ItemIsSelectable)
                    
                    self.seat_items[seat.get("id")] = {
                        "item": seat_item,
                        "info": seat,
                        "images": seat_images
                    }
            
            # Add car type label
            car_label = self.scene.addText(f"{car_type} - {selected_car.get('name', '')}")
            car_label.setDefaultTextColor(QColor(0, 0, 0))
            car_label.setPos(start_x + (col_count * x_spacing) / 2 - 100, 20)
            
            # Add luggage icons at the bottom
            if os.path.exists(image_paths['luggage']):
                luggage_pixmap = QPixmap(image_paths['luggage'])
                if not luggage_pixmap.isNull():
                    luggage_icon = luggage_pixmap.scaled(30, 30, Qt.AspectRatioMode.KeepAspectRatio)
                    luggage_positions = [(120, 330), (180, 330)]  # Bottom left area
                    for x, y in luggage_positions:
                        luggage_item = QGraphicsPixmapItem(luggage_icon)
                        self.scene.addItem(luggage_item)
                        luggage_item.setPos(x, y)
            
            # Fit the view to the scene content
            self.seatMapView.fitInView(self.scene.sceneRect(), Qt.AspectRatioMode.KeepAspectRatio)
            
            # Clear selections
            self.selected_seats.clear()
            self.selectedSeatsList.clear()
            
        except Exception as e:
            logger.error(f"Error loading seat map: {str(e)}")
            self.show_error(f"Failed to load seat map: {str(e)}")
    
    def handle_seat_click(self, event):
        """Handle seat selection clicks"""
        try:
            pos = self.seatMapView.mapToScene(event.pos())
            item = self.scene.itemAt(pos, self.seatMapView.transform())
            
            if not item:
                return
                
            seat_id = item.data(0)
            is_available = item.data(1)
            
            if not seat_id or not is_available:
                return
                
            # Get seat info
            seat_info = next((s for s in self.current_seats if s['id'] == seat_id), None)
            if not seat_info:
                return
                
            seat_text = f"Seat {seat_info['rowDescription']}{seat_info['columnDescription']}"
                
            # Toggle selection
            if seat_id in self.selected_seats:
                self.selected_seats.remove(seat_id)
                item.setPixmap(self.seat_items[seat_id]['images']['available'])
                
                # Remove from list
                items = self.selectedSeatsList.findItems(seat_text, Qt.MatchFlag.MatchExactly)
                for list_item in items:
                    self.selectedSeatsList.takeItem(self.selectedSeatsList.row(list_item))
            else:
                self.selected_seats.add(seat_id)
                item.setPixmap(self.seat_items[seat_id]['images']['selected'])
                self.selectedSeatsList.addItem(seat_text)
            
            # Update book button and passenger details group
            has_selected_seats = len(self.selected_seats) > 0
            self.bookButton.setEnabled(has_selected_seats)
            self.passengerDetailsGroup.setEnabled(has_selected_seats)
            
            # Pre-fill phone number if available
            if has_selected_seats and self.phoneLineEdit.text():
                self.phoneInput.setText(self.phoneLineEdit.text())
                
        except Exception as e:
            logger.error(f"Error handling seat click: {str(e)}")
            self.show_error(f"Failed to process selection: {str(e)}")
            
    async def book_ticket(self):
        """Book tickets for selected seats"""
        try:
            if not self.selected_seats:
                QMessageBox.warning(self, "Error", "Please select at least one seat")
                return
                
            # Get passenger details
            passenger_name = self.nameInput.text().strip()
            passenger_phone = self.phoneInput.text().strip()
            
            if not passenger_name or not passenger_phone:
                QMessageBox.warning(self, "Error", "Please enter passenger details")
                return
                
            # Book tickets for each selected seat
            for seat_id in self.selected_seats:
                result = await self.client.book_ticket(
                    self.current_trip,
                    seat_id,
                    passenger_name,
                    passenger_phone
                )
                
                if not result:
                    QMessageBox.warning(self, "Error", f"Failed to book ticket for seat {seat_id}")
                    continue
                    
            QMessageBox.information(self, "Success", "Tickets booked successfully!")
            
            # Clear selections and refresh
            self.selected_seats.clear()
            self.selectedSeatsList.clear()
            await self.load_seat_map()
            await self.refresh_tickets()
            
        except Exception as e:
            logger.error(f"Error booking tickets: {str(e)}")
            QMessageBox.warning(self, "Error", f"Failed to book tickets: {str(e)}")

    async def refresh_tickets(self):
        try:
            if not self.access_token:
                self.show_error("Please verify your OTP first")
                return
                
            self.statusbar.showMessage("Fetching tickets...")
            tickets = await self.client.get_ticket_details()
            
            if tickets and "data" in tickets:
                # Clear and populate tickets table
                self.ticketsTable.setRowCount(0)
                for ticket in tickets["data"]:
                    row = self.ticketsTable.rowCount()
                    self.ticketsTable.insertRow(row)
                    
                    self.ticketsTable.setItem(row, 0, QTableWidgetItem(ticket["ticketNo"]))
                    self.ticketsTable.setItem(row, 1, QTableWidgetItem(ticket["boardingStation"]))
                    self.ticketsTable.setItem(row, 2, QTableWidgetItem(ticket["landingStation"]))
                    self.ticketsTable.setItem(row, 3, QTableWidgetItem(ticket["boardingDate"].split("T")[0]))
                    self.ticketsTable.setItem(row, 4, QTableWidgetItem(ticket["statusValue"]))
                
                self.statusbar.showMessage("Tickets refreshed")
            else:
                self.show_error("No tickets found")
        except Exception as e:
            self.show_error(f"Refresh error: {str(e)}")
            
    def show_error(self, message):
        self.statusbar.showMessage("Error")
        QMessageBox.critical(self, "Error", message)
        
def main():
    try:
        # Create QApplication instance
        app = QApplication(sys.argv)
        
        # Create event loop
        loop = asyncio.new_event_loop()
        asyncio.set_event_loop(loop)
        
        # Show splash screen
        splash = SplashScreen()
        splash.show()
        splash.show_message("Creating database tables...")
        
        # Create database tables
        create_db_and_tables()
        
        # Create main window with splash screen
        window = MainWindow(splash)
        
        # Function to finish initialization
        def finish_init():
            window.show()
            splash.finish(window)
        
        # Use timer to give splash screen time to appear
        QTimer.singleShot(1500, finish_init)
        
        # Start the application
        sys.exit(app.exec())
        
    except Exception as e:
        print(f"Error in main: {str(e)}")
        sys.exit(1)
    finally:
        if 'loop' in locals():
            loop.close()

if __name__ == "__main__":
    # Set Windows specific event loop policy
    if sys.platform.startswith('win'):
        asyncio.set_event_loop_policy(asyncio.WindowsSelectorEventLoopPolicy())
    main()
