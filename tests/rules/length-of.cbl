       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 REC.
           05 ROW-TEXT PIC X(4) OCCURS 3.
       01 N PIC 99.
       PROCEDURE DIVISION.
       MAIN-PARA.
           MOVE LENGTH OF REC TO N
           DISPLAY N
           COMPUTE N = LENGTH OF ROW-TEXT * 2
           DISPLAY N
           IF LENGTH OF ROW-TEXT(1) = 4
               DISPLAY "four"
           END-IF
           STOP RUN.
