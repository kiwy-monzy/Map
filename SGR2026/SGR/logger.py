import logging


class Logger:
    """
    A class that provides a variable logger for event logging in Python modules.
    """

    def __init__(self, name=None):
        """
        Initializes the Logger instance.

        Args:
            name (str, optional): The name of the logger. If not provided,
                the name of the current module is used.
        """

        self.logger = logging.getLogger(name or __name__)

    def set_level(self, level):
        """
        Sets the logging level for the logger.

        Args:
            level (int): The logging level (e.g., logging.DEBUG, logging.INFO, etc.).
        """

        self.logger.setLevel(level)

    def set_handler(self, handler):
        """
        Sets the handler for the logger.

        Args:
            handler (logging.Handler): The logging handler to use.
        """

        self.logger.addHandler(handler)

    def debug(self, message, *args, **kwargs):
        """
        Logs a debug message.

        Args:
            message (str): The message to log.
            *args: Additional arguments to be formatted with the message.
            **kwargs: Keyword arguments to be formatted with the message.
        """

        self.logger.debug(message, *args, **kwargs)

    def info(self, message, *args, **kwargs):
        """
        Logs an informational message.

        Args:
            message (str): The message to log.
            *args: Additional arguments to be formatted with the message.
            **kwargs: Keyword arguments to be formatted with the message.
        """

        self.logger.info(message, *args, **kwargs)

    def warning(self, message, *args, **kwargs):
        """
        Logs a warning message.

        Args:
            message (str): The message to log.
            *args: Additional arguments to be formatted with the message.
            **kwargs: Keyword arguments to be formatted with the message.
        """

        self.logger.warning(message, *args, **kwargs)

    def error(self, message, *args, **kwargs):
        """
        Logs an error message.

        Args:
            message (str): The message to log.
            *args: Additional arguments to be formatted with the message.
            **kwargs: Keyword arguments to be formatted with the message.
        """

        self.logger.error(message, *args, **kwargs)

    def critical(self, message, *args, **kwargs):
        """
        Logs a critical message.

        Args:
            message (str): The message to log.
            *args: Additional arguments to be formatted with the message.
            **kwargs: Keyword arguments to be formatted with the message.
        """

        self.logger.critical(message, *args, **kwargs)


# Example usage
logger = Logger()  # Create a logger instance
logger.set_level(logging.DEBUG)  # Set the logging level
