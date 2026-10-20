# -*- coding: utf-8 -*-

################################################################################
## Form generated from reading UI file 'form.ui'
##
## Created by: Qt User Interface Compiler version 6.6.1
##
## WARNING! All changes made in this file will be lost when recompiling UI file!
################################################################################

from PySide6.QtCore import (QCoreApplication, QDate, QDateTime, QLocale,
    QMetaObject, QObject, QPoint, QRect,
    QSize, QTime, QUrl, Qt)
from PySide6.QtGui import (QBrush, QColor, QConicalGradient, QCursor,
    QFont, QFontDatabase, QGradient, QIcon,
    QImage, QKeySequence, QLinearGradient, QPainter,
    QPalette, QPixmap, QRadialGradient, QTransform)
from PySide6.QtWidgets import (QApplication, QComboBox, QDateEdit, QFormLayout,
    QGraphicsView, QGroupBox, QHBoxLayout, QHeaderView,
    QLabel, QLineEdit, QListWidget, QListWidgetItem,
    QMainWindow, QPushButton, QSizePolicy, QSpinBox,
    QStatusBar, QTabWidget, QTableWidget, QTableWidgetItem,
    QVBoxLayout, QWidget)

class Ui_MainWindow(object):
    def setupUi(self, MainWindow):
        if not MainWindow.objectName():
            MainWindow.setObjectName(u"MainWindow")
        MainWindow.resize(1024, 768)
        self.centralwidget = QWidget(MainWindow)
        self.centralwidget.setObjectName(u"centralwidget")
        self.verticalLayout = QVBoxLayout(self.centralwidget)
        self.verticalLayout.setObjectName(u"verticalLayout")
        self.tabWidget = QTabWidget(self.centralwidget)
        self.tabWidget.setObjectName(u"tabWidget")
        self.searchTab = QWidget()
        self.searchTab.setObjectName(u"searchTab")
        self.verticalLayout_2 = QVBoxLayout(self.searchTab)
        self.verticalLayout_2.setObjectName(u"verticalLayout_2")
        self.formLayout = QFormLayout()
        self.formLayout.setObjectName(u"formLayout")
        self.fromLabel = QLabel(self.searchTab)
        self.fromLabel.setObjectName(u"fromLabel")

        self.formLayout.setWidget(0, QFormLayout.LabelRole, self.fromLabel)

        self.fromComboBox = QComboBox(self.searchTab)
        self.fromComboBox.setObjectName(u"fromComboBox")

        self.formLayout.setWidget(0, QFormLayout.FieldRole, self.fromComboBox)

        self.toLabel = QLabel(self.searchTab)
        self.toLabel.setObjectName(u"toLabel")

        self.formLayout.setWidget(1, QFormLayout.LabelRole, self.toLabel)

        self.toComboBox = QComboBox(self.searchTab)
        self.toComboBox.setObjectName(u"toComboBox")

        self.formLayout.setWidget(1, QFormLayout.FieldRole, self.toComboBox)

        self.dateLabel = QLabel(self.searchTab)
        self.dateLabel.setObjectName(u"dateLabel")

        self.formLayout.setWidget(2, QFormLayout.LabelRole, self.dateLabel)

        self.travelDateEdit = QDateEdit(self.searchTab)
        self.travelDateEdit.setObjectName(u"travelDateEdit")

        self.formLayout.setWidget(2, QFormLayout.FieldRole, self.travelDateEdit)

        self.passengersLabel = QLabel(self.searchTab)
        self.passengersLabel.setObjectName(u"passengersLabel")

        self.formLayout.setWidget(3, QFormLayout.LabelRole, self.passengersLabel)

        self.passengersSpinBox = QSpinBox(self.searchTab)
        self.passengersSpinBox.setObjectName(u"passengersSpinBox")
        self.passengersSpinBox.setMinimum(1)
        self.passengersSpinBox.setMaximum(5)

        self.formLayout.setWidget(3, QFormLayout.FieldRole, self.passengersSpinBox)


        self.verticalLayout_2.addLayout(self.formLayout)

        self.searchButton = QPushButton(self.searchTab)
        self.searchButton.setObjectName(u"searchButton")

        self.verticalLayout_2.addWidget(self.searchButton)

        self.tripsTable = QTableWidget(self.searchTab)
        if (self.tripsTable.columnCount() < 3):
            self.tripsTable.setColumnCount(3)
        __qtablewidgetitem = QTableWidgetItem()
        self.tripsTable.setHorizontalHeaderItem(0, __qtablewidgetitem)
        __qtablewidgetitem1 = QTableWidgetItem()
        self.tripsTable.setHorizontalHeaderItem(1, __qtablewidgetitem1)
        __qtablewidgetitem2 = QTableWidgetItem()
        self.tripsTable.setHorizontalHeaderItem(2, __qtablewidgetitem2)
        self.tripsTable.setObjectName(u"tripsTable")

        self.verticalLayout_2.addWidget(self.tripsTable)

        self.tabWidget.addTab(self.searchTab, "")
        self.bookingTab = QWidget()
        self.bookingTab.setObjectName(u"bookingTab")
        self.verticalLayout_3 = QVBoxLayout(self.bookingTab)
        self.verticalLayout_3.setObjectName(u"verticalLayout_3")
        self.formLayout_2 = QFormLayout()
        self.formLayout_2.setObjectName(u"formLayout_2")
        self.phoneLabel = QLabel(self.bookingTab)
        self.phoneLabel.setObjectName(u"phoneLabel")

        self.formLayout_2.setWidget(0, QFormLayout.LabelRole, self.phoneLabel)

        self.horizontalLayout = QHBoxLayout()
        self.horizontalLayout.setObjectName(u"horizontalLayout")
        self.phoneLineEdit = QLineEdit(self.bookingTab)
        self.phoneLineEdit.setObjectName(u"phoneLineEdit")

        self.horizontalLayout.addWidget(self.phoneLineEdit)

        self.requestOtpButton = QPushButton(self.bookingTab)
        self.requestOtpButton.setObjectName(u"requestOtpButton")

        self.horizontalLayout.addWidget(self.requestOtpButton)


        self.formLayout_2.setLayout(0, QFormLayout.FieldRole, self.horizontalLayout)

        self.otpLabel = QLabel(self.bookingTab)
        self.otpLabel.setObjectName(u"otpLabel")

        self.formLayout_2.setWidget(1, QFormLayout.LabelRole, self.otpLabel)

        self.horizontalLayout_2 = QHBoxLayout()
        self.horizontalLayout_2.setObjectName(u"horizontalLayout_2")
        self.otpLineEdit = QLineEdit(self.bookingTab)
        self.otpLineEdit.setObjectName(u"otpLineEdit")

        self.horizontalLayout_2.addWidget(self.otpLineEdit)

        self.verifyOtpButton = QPushButton(self.bookingTab)
        self.verifyOtpButton.setObjectName(u"verifyOtpButton")

        self.horizontalLayout_2.addWidget(self.verifyOtpButton)


        self.formLayout_2.setLayout(1, QFormLayout.FieldRole, self.horizontalLayout_2)


        self.verticalLayout_3.addLayout(self.formLayout_2)

        self.seatMapGroup = QGroupBox(self.bookingTab)
        self.seatMapGroup.setObjectName(u"seatMapGroup")
        self.verticalLayout_5 = QVBoxLayout(self.seatMapGroup)
        self.verticalLayout_5.setObjectName(u"verticalLayout_5")
        self.seatInstructionsLabel = QLabel(self.seatMapGroup)
        self.seatInstructionsLabel.setObjectName(u"seatInstructionsLabel")
        self.seatInstructionsLabel.setAlignment(Qt.AlignCenter)

        self.verticalLayout_5.addWidget(self.seatInstructionsLabel)

        self.seatMapView = QGraphicsView(self.seatMapGroup)
        self.seatMapView.setObjectName(u"seatMapView")
        self.seatMapView.setMinimumSize(QSize(600, 400))
        self.seatMapView.setAlignment(Qt.AlignCenter)

        self.verticalLayout_5.addWidget(self.seatMapView)

        self.horizontalLayout_3 = QHBoxLayout()
        self.horizontalLayout_3.setObjectName(u"horizontalLayout_3")
        self.legendAvailable = QLabel(self.seatMapGroup)
        self.legendAvailable.setObjectName(u"legendAvailable")

        self.horizontalLayout_3.addWidget(self.legendAvailable)

        self.legendOccupied = QLabel(self.seatMapGroup)
        self.legendOccupied.setObjectName(u"legendOccupied")

        self.horizontalLayout_3.addWidget(self.legendOccupied)

        self.legendSelected = QLabel(self.seatMapGroup)
        self.legendSelected.setObjectName(u"legendSelected")

        self.horizontalLayout_3.addWidget(self.legendSelected)


        self.verticalLayout_5.addLayout(self.horizontalLayout_3)

        self.selectedSeatsLabel = QLabel(self.seatMapGroup)
        self.selectedSeatsLabel.setObjectName(u"selectedSeatsLabel")

        self.verticalLayout_5.addWidget(self.selectedSeatsLabel)

        self.selectedSeatsList = QListWidget(self.seatMapGroup)
        self.selectedSeatsList.setObjectName(u"selectedSeatsList")

        self.verticalLayout_5.addWidget(self.selectedSeatsList)


        self.verticalLayout_3.addWidget(self.seatMapGroup)

        self.passengerDetailsGroup = QGroupBox(self.bookingTab)
        self.passengerDetailsGroup.setObjectName(u"passengerDetailsGroup")
        self.formLayout_3 = QFormLayout(self.passengerDetailsGroup)
        self.formLayout_3.setObjectName(u"formLayout_3")
        self.nameLabel = QLabel(self.passengerDetailsGroup)
        self.nameLabel.setObjectName(u"nameLabel")

        self.formLayout_3.setWidget(0, QFormLayout.LabelRole, self.nameLabel)

        self.nameLineEdit = QLineEdit(self.passengerDetailsGroup)
        self.nameLineEdit.setObjectName(u"nameLineEdit")

        self.formLayout_3.setWidget(0, QFormLayout.FieldRole, self.nameLineEdit)

        self.emailLabel = QLabel(self.passengerDetailsGroup)
        self.emailLabel.setObjectName(u"emailLabel")

        self.formLayout_3.setWidget(1, QFormLayout.LabelRole, self.emailLabel)

        self.emailLineEdit = QLineEdit(self.passengerDetailsGroup)
        self.emailLineEdit.setObjectName(u"emailLineEdit")

        self.formLayout_3.setWidget(1, QFormLayout.FieldRole, self.emailLineEdit)

        self.idLabel = QLabel(self.passengerDetailsGroup)
        self.idLabel.setObjectName(u"idLabel")

        self.formLayout_3.setWidget(2, QFormLayout.LabelRole, self.idLabel)

        self.idLineEdit = QLineEdit(self.passengerDetailsGroup)
        self.idLineEdit.setObjectName(u"idLineEdit")

        self.formLayout_3.setWidget(2, QFormLayout.FieldRole, self.idLineEdit)


        self.verticalLayout_3.addWidget(self.passengerDetailsGroup)

        self.bookButton = QPushButton(self.bookingTab)
        self.bookButton.setObjectName(u"bookButton")

        self.verticalLayout_3.addWidget(self.bookButton)

        self.tabWidget.addTab(self.bookingTab, "")
        self.ticketsTab = QWidget()
        self.ticketsTab.setObjectName(u"ticketsTab")
        self.verticalLayout_4 = QVBoxLayout(self.ticketsTab)
        self.verticalLayout_4.setObjectName(u"verticalLayout_4")
        self.ticketsTable = QTableWidget(self.ticketsTab)
        if (self.ticketsTable.columnCount() < 5):
            self.ticketsTable.setColumnCount(5)
        __qtablewidgetitem3 = QTableWidgetItem()
        self.ticketsTable.setHorizontalHeaderItem(0, __qtablewidgetitem3)
        __qtablewidgetitem4 = QTableWidgetItem()
        self.ticketsTable.setHorizontalHeaderItem(1, __qtablewidgetitem4)
        __qtablewidgetitem5 = QTableWidgetItem()
        self.ticketsTable.setHorizontalHeaderItem(2, __qtablewidgetitem5)
        __qtablewidgetitem6 = QTableWidgetItem()
        self.ticketsTable.setHorizontalHeaderItem(3, __qtablewidgetitem6)
        __qtablewidgetitem7 = QTableWidgetItem()
        self.ticketsTable.setHorizontalHeaderItem(4, __qtablewidgetitem7)
        self.ticketsTable.setObjectName(u"ticketsTable")

        self.verticalLayout_4.addWidget(self.ticketsTable)

        self.refreshTicketsButton = QPushButton(self.ticketsTab)
        self.refreshTicketsButton.setObjectName(u"refreshTicketsButton")

        self.verticalLayout_4.addWidget(self.refreshTicketsButton)

        self.tabWidget.addTab(self.ticketsTab, "")

        self.verticalLayout.addWidget(self.tabWidget)

        MainWindow.setCentralWidget(self.centralwidget)
        self.statusbar = QStatusBar(MainWindow)
        self.statusbar.setObjectName(u"statusbar")
        MainWindow.setStatusBar(self.statusbar)

        self.retranslateUi(MainWindow)

        self.tabWidget.setCurrentIndex(0)


        QMetaObject.connectSlotsByName(MainWindow)
    # setupUi

    def retranslateUi(self, MainWindow):
        MainWindow.setWindowTitle(QCoreApplication.translate("MainWindow", u"SGR Ticketing System", None))
        self.fromLabel.setText(QCoreApplication.translate("MainWindow", u"From:", None))
        self.toLabel.setText(QCoreApplication.translate("MainWindow", u"To:", None))
        self.dateLabel.setText(QCoreApplication.translate("MainWindow", u"Travel Date:", None))
        self.passengersLabel.setText(QCoreApplication.translate("MainWindow", u"Passengers:", None))
        self.searchButton.setText(QCoreApplication.translate("MainWindow", u"Search Trips", None))
        ___qtablewidgetitem = self.tripsTable.horizontalHeaderItem(0)
        ___qtablewidgetitem.setText(QCoreApplication.translate("MainWindow", u"Trip ID", None));
        ___qtablewidgetitem1 = self.tripsTable.horizontalHeaderItem(1)
        ___qtablewidgetitem1.setText(QCoreApplication.translate("MainWindow", u"Time", None));
        ___qtablewidgetitem2 = self.tripsTable.horizontalHeaderItem(2)
        ___qtablewidgetitem2.setText(QCoreApplication.translate("MainWindow", u"Price", None));
        self.tabWidget.setTabText(self.tabWidget.indexOf(self.searchTab), QCoreApplication.translate("MainWindow", u"Search Trips", None))
        self.phoneLabel.setText(QCoreApplication.translate("MainWindow", u"Phone Number:", None))
        self.requestOtpButton.setText(QCoreApplication.translate("MainWindow", u"Request OTP", None))
        self.otpLabel.setText(QCoreApplication.translate("MainWindow", u"OTP:", None))
        self.verifyOtpButton.setText(QCoreApplication.translate("MainWindow", u"Verify OTP", None))
        self.seatMapGroup.setTitle(QCoreApplication.translate("MainWindow", u"Seat Selection", None))
        self.seatInstructionsLabel.setText(QCoreApplication.translate("MainWindow", u"Click on available (green) seats to select them. Click again to deselect.", None))
#if QT_CONFIG(tooltip)
        self.seatMapView.setToolTip(QCoreApplication.translate("MainWindow", u"Seat Map - Letters (A-E) represent columns, numbers represent rows", None))
#endif // QT_CONFIG(tooltip)
        self.legendAvailable.setText(QCoreApplication.translate("MainWindow", u"Available", None))
#if QT_CONFIG(tooltip)
        self.legendAvailable.setToolTip(QCoreApplication.translate("MainWindow", u"Green seats are available for selection", None))
#endif // QT_CONFIG(tooltip)
        self.legendOccupied.setText(QCoreApplication.translate("MainWindow", u"Occupied", None))
#if QT_CONFIG(tooltip)
        self.legendOccupied.setToolTip(QCoreApplication.translate("MainWindow", u"Red seats are already occupied", None))
#endif // QT_CONFIG(tooltip)
        self.legendSelected.setText(QCoreApplication.translate("MainWindow", u"Selected", None))
#if QT_CONFIG(tooltip)
        self.legendSelected.setToolTip(QCoreApplication.translate("MainWindow", u"Blue seats are your current selection", None))
#endif // QT_CONFIG(tooltip)
        self.selectedSeatsLabel.setText(QCoreApplication.translate("MainWindow", u"Your Selected Seats:", None))
#if QT_CONFIG(tooltip)
        self.selectedSeatsList.setToolTip(QCoreApplication.translate("MainWindow", u"List of seats you have selected", None))
#endif // QT_CONFIG(tooltip)
        self.passengerDetailsGroup.setTitle(QCoreApplication.translate("MainWindow", u"Passenger Details", None))
        self.nameLabel.setText(QCoreApplication.translate("MainWindow", u"Name:", None))
        self.emailLabel.setText(QCoreApplication.translate("MainWindow", u"Email:", None))
        self.idLabel.setText(QCoreApplication.translate("MainWindow", u"ID Number:", None))
        self.bookButton.setText(QCoreApplication.translate("MainWindow", u"Book Ticket", None))
        self.tabWidget.setTabText(self.tabWidget.indexOf(self.bookingTab), QCoreApplication.translate("MainWindow", u"Booking", None))
        ___qtablewidgetitem3 = self.ticketsTable.horizontalHeaderItem(0)
        ___qtablewidgetitem3.setText(QCoreApplication.translate("MainWindow", u"Ticket No", None));
        ___qtablewidgetitem4 = self.ticketsTable.horizontalHeaderItem(1)
        ___qtablewidgetitem4.setText(QCoreApplication.translate("MainWindow", u"From", None));
        ___qtablewidgetitem5 = self.ticketsTable.horizontalHeaderItem(2)
        ___qtablewidgetitem5.setText(QCoreApplication.translate("MainWindow", u"To", None));
        ___qtablewidgetitem6 = self.ticketsTable.horizontalHeaderItem(3)
        ___qtablewidgetitem6.setText(QCoreApplication.translate("MainWindow", u"Date", None));
        ___qtablewidgetitem7 = self.ticketsTable.horizontalHeaderItem(4)
        ___qtablewidgetitem7.setText(QCoreApplication.translate("MainWindow", u"Status", None));
        self.refreshTicketsButton.setText(QCoreApplication.translate("MainWindow", u"Refresh", None))
        self.tabWidget.setTabText(self.tabWidget.indexOf(self.ticketsTab), QCoreApplication.translate("MainWindow", u"My Tickets", None))
    # retranslateUi

