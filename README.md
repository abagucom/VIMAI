chmod +x install.sh
./install.sh

chmod +x start.sh
screen -S vimai -X quit   # stop any existing vimai session (if needed)
./start.sh

## To stop the session

screen -X quit